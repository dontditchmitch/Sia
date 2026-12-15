use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

const REGISTRY_FILE: &str = "registry.json";
const MAX_METADATA_ITEMS: u64 = 1_000_000;
const MAX_STRING_BYTES: u64 = 1_048_576;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelRecord {
    pub id: String,
    pub name: String,
    pub architecture: String,
    pub file_type: Option<u32>,
    pub parameter_count: Option<u64>,
    pub file_size_bytes: u64,
    pub path: String,
    pub imported_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ModelRegistry {
    schema_version: u32,
    models: Vec<ModelRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFit {
    pub model_id: String,
    pub estimated_memory_bytes: u64,
    pub safe_memory_budget_bytes: u64,
    pub likely_to_fit: bool,
    pub guidance: String,
}

#[derive(Debug, Default)]
struct GgufMetadata {
    name: Option<String>,
    architecture: Option<String>,
    file_type: Option<u32>,
    parameter_count: Option<u64>,
}

fn read_u32<R: Read>(reader: &mut R) -> Result<u32, String> {
    let mut bytes = [0; 4];
    reader
        .read_exact(&mut bytes)
        .map_err(|e| format!("Truncated GGUF header or metadata: {e}"))?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u64<R: Read>(reader: &mut R) -> Result<u64, String> {
    let mut bytes = [0; 8];
    reader
        .read_exact(&mut bytes)
        .map_err(|e| format!("Truncated GGUF header or metadata: {e}"))?;
    Ok(u64::from_le_bytes(bytes))
}

fn read_string<R: Read>(reader: &mut R) -> Result<String, String> {
    let len = read_u64(reader)?;
    if len > MAX_STRING_BYTES {
        return Err(format!(
            "GGUF string length {len} exceeds the safety limit."
        ));
    }
    let mut bytes = vec![0; len as usize];
    reader
        .read_exact(&mut bytes)
        .map_err(|e| format!("Truncated GGUF string: {e}"))?;
    String::from_utf8(bytes).map_err(|_| "GGUF metadata contains a non-UTF-8 string.".to_owned())
}

fn skip_value<R: Read>(reader: &mut R, value_type: u32) -> Result<Option<u64>, String> {
    skip_value_depth(reader, value_type, 0)
}

fn skip_value_depth<R: Read>(
    reader: &mut R,
    value_type: u32,
    depth: u32,
) -> Result<Option<u64>, String> {
    if depth > 32 {
        return Err("GGUF metadata array nesting exceeds the safety limit.".to_owned());
    }
    let mut bytes = [0; 8];
    let width = match value_type {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4 | 5 | 6 => 4,
        10 | 11 | 12 => 8,
        8 => {
            let _ = read_string(reader)?;
            return Ok(None);
        }
        9 => {
            let element_type = read_u32(reader)?;
            let count = read_u64(reader)?;
            if count > MAX_METADATA_ITEMS {
                return Err("GGUF metadata array is too large.".to_owned());
            }
            for _ in 0..count {
                let _ = skip_value_depth(reader, element_type, depth + 1)?;
            }
            return Ok(None);
        }
        _ => {
            return Err(format!(
                "Unsupported GGUF metadata value type {value_type}."
            ))
        }
    };
    reader
        .read_exact(&mut bytes[..width])
        .map_err(|e| format!("Truncated GGUF metadata value: {e}"))?;
    let value = match value_type {
        4 => Some(u32::from_le_bytes(bytes[..4].try_into().unwrap()) as u64),
        10 => Some(u64::from_le_bytes(bytes)),
        _ => None,
    };
    Ok(value)
}

fn parse_gguf(path: &Path) -> Result<GgufMetadata, String> {
    let file = File::open(path).map_err(|e| format!("Could not open model file: {e}"))?;
    let mut reader = BufReader::new(file);
    let mut magic = [0; 4];
    reader
        .read_exact(&mut magic)
        .map_err(|e| format!("File is too small to be a GGUF model: {e}"))?;
    if &magic != b"GGUF" {
        return Err("Unsupported model format: expected a GGUF file.".to_owned());
    }
    let version = read_u32(&mut reader)?;
    if !(2..=3).contains(&version) {
        return Err(format!(
            "GGUF version {version} is not supported; Sia supports GGUF v2 and v3."
        ));
    }
    let tensor_count = read_u64(&mut reader)?;
    let metadata_count = read_u64(&mut reader)?;
    if tensor_count == 0 || tensor_count > 10_000_000 {
        return Err(
            "GGUF tensor count is invalid or outside the supported safety limits.".to_owned(),
        );
    }
    if metadata_count > MAX_METADATA_ITEMS {
        return Err("GGUF metadata count exceeds the supported safety limit.".to_owned());
    }
    let mut metadata = GgufMetadata::default();
    for _ in 0..metadata_count {
        let key = read_string(&mut reader)?;
        let value_type = read_u32(&mut reader)?;
        if key == "general.name" || key == "general.architecture" {
            if value_type != 8 {
                return Err(format!("GGUF field {key} has an unexpected value type."));
            }
            let value = read_string(&mut reader)?;
            if key == "general.name" {
                metadata.name = Some(value);
            } else {
                metadata.architecture = Some(value);
            }
        } else {
            let value = skip_value(&mut reader, value_type)?;
            if key == "general.file_type" {
                metadata.file_type = value.map(|v| v as u32);
            }
            if key == "general.parameter_count" {
                metadata.parameter_count = value;
            }
        }
    }
    let architecture = metadata.architecture.as_deref().unwrap_or_default();
    if architecture.is_empty() {
        return Err("GGUF metadata does not declare general.architecture.".to_owned());
    }
    if metadata
        .name
        .as_deref()
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        metadata.name = Some(
            path.file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("Imported GGUF model")
                .to_owned(),
        );
    }
    Ok(metadata)
}

fn app_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve Sia application-data directory: {e}"))
}

fn registry_path(root: &Path) -> PathBuf {
    root.join("models").join(REGISTRY_FILE)
}

fn load_registry(root: &Path) -> Result<ModelRegistry, String> {
    let path = registry_path(root);
    if !path.exists() {
        return Ok(ModelRegistry {
            schema_version: 1,
            models: Vec::new(),
        });
    }
    let bytes = fs::read(path).map_err(|e| format!("Could not read model registry: {e}"))?;
    let registry: ModelRegistry =
        serde_json::from_slice(&bytes).map_err(|e| format!("Model registry is invalid: {e}"))?;
    if registry.schema_version != 1 {
        return Err(format!(
            "Unsupported model registry schema {}.",
            registry.schema_version
        ));
    }
    Ok(registry)
}

fn save_registry(root: &Path, registry: &ModelRegistry) -> Result<(), String> {
    let path = registry_path(root);
    let bytes = serde_json::to_vec_pretty(registry)
        .map_err(|e| format!("Could not serialize model registry: {e}"))?;
    let temp = path.with_extension("json.tmp");
    let mut file =
        File::create(&temp).map_err(|e| format!("Could not create model registry: {e}"))?;
    file.write_all(&bytes)
        .map_err(|e| format!("Could not write model registry: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("Could not flush model registry: {e}"))?;
    let backup = path.with_extension("json.bak");
    if path.exists() {
        fs::copy(&path, &backup).map_err(|e| format!("Could not back up model registry: {e}"))?;
        fs::remove_file(&path).map_err(|e| format!("Could not replace model registry: {e}"))?;
    }
    if let Err(error) = fs::rename(&temp, &path) {
        if backup.exists() && !path.exists() {
            let _ = fs::copy(&backup, &path);
        }
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not finalize model registry: {error}"));
    }
    Ok(())
}

pub fn list(root: &Path) -> Result<Vec<ModelRecord>, String> {
    fs::create_dir_all(root.join("models"))
        .map_err(|e| format!("Could not initialize models directory: {e}"))?;
    Ok(load_registry(root)?.models)
}

pub fn import(
    root: &Path,
    source: &str,
    display_name: Option<String>,
) -> Result<ModelRecord, String> {
    let source_path = Path::new(source.trim());
    if source.trim().is_empty() {
        return Err("Enter the full path to a local GGUF model file.".to_owned());
    }
    let canonical = source_path
        .canonicalize()
        .map_err(|e| format!("Model path could not be opened: {e}"))?;
    if !canonical.is_file() {
        return Err("The selected model path is not a file.".to_owned());
    }
    if canonical
        .extension()
        .and_then(|v| v.to_str())
        .map(|v| !v.eq_ignore_ascii_case("gguf"))
        .unwrap_or(true)
    {
        return Err("Only .gguf model files are supported in this milestone.".to_owned());
    }
    let file_size = fs::metadata(&canonical)
        .map_err(|e| format!("Could not inspect model file: {e}"))?
        .len();
    if file_size < 24 {
        return Err("The model file is too small to contain a valid GGUF header.".to_owned());
    }
    let parsed = parse_gguf(&canonical)?;
    let root = root.to_path_buf();
    let mut registry = load_registry(&root)?;
    let models_dir = root.join("models");
    fs::create_dir_all(&models_dir)
        .map_err(|e| format!("Could not initialize models directory: {e}"))?;
    let source_name = canonical
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("Model filename is not valid UTF-8.")?;
    let safe_name: String = source_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let nonce = timestamp.as_nanos();
    let destination = models_dir.join(format!("{nonce}-{}-{safe_name}", std::process::id()));
    fs::copy(&canonical, &destination)
        .map_err(|e| format!("Could not copy model into Sia storage: {e}"))?;
    let id = format!("model-{nonce}-{}", std::process::id());
    let record = ModelRecord {
        id,
        name: display_name
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(parsed.name.unwrap_or_else(|| safe_name.clone())),
        architecture: parsed.architecture.unwrap_or_else(|| "unknown".to_owned()),
        file_type: parsed.file_type,
        parameter_count: parsed.parameter_count,
        file_size_bytes: file_size,
        path: destination.display().to_string(),
        imported_at: timestamp.as_millis() as u64,
    };
    registry.schema_version = 1;
    registry.models.push(record.clone());
    if let Err(error) = save_registry(&root, &registry) {
        let _ = fs::remove_file(&destination);
        return Err(error);
    }
    Ok(record)
}

#[tauri::command]
pub fn list_models(app: AppHandle) -> Result<Vec<ModelRecord>, String> {
    let root = app_root(&app)?;
    list(&root)
}

#[tauri::command]
pub fn import_model(
    app: AppHandle,
    source_path: String,
    display_name: Option<String>,
) -> Result<ModelRecord, String> {
    let root = app_root(&app)?;
    import(&root, &source_path, display_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "sia-model-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn write_string(file: &mut File, value: &str) {
        file.write_all(&(value.len() as u64).to_le_bytes()).unwrap();
        file.write_all(value.as_bytes()).unwrap();
    }

    fn fixture(path: &Path) {
        let mut file = File::create(path).unwrap();
        file.write_all(b"GGUF").unwrap();
        file.write_all(&3u32.to_le_bytes()).unwrap();
        file.write_all(&1u64.to_le_bytes()).unwrap();
        file.write_all(&2u64.to_le_bytes()).unwrap();
        write_string(&mut file, "general.architecture");
        file.write_all(&8u32.to_le_bytes()).unwrap();
        write_string(&mut file, "llama");
        write_string(&mut file, "general.name");
        file.write_all(&8u32.to_le_bytes()).unwrap();
        write_string(&mut file, "Test model");
    }

    #[test]
    fn parses_valid_gguf_metadata() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let file = root.join("test.gguf");
        fixture(&file);
        let parsed = parse_gguf(&file).unwrap();
        assert_eq!(parsed.architecture.as_deref(), Some("llama"));
        assert_eq!(parsed.name.as_deref(), Some("Test model"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_excessively_nested_metadata_arrays() {
        let mut bytes = Vec::new();
        for _ in 0..34 {
            bytes.extend_from_slice(&9u32.to_le_bytes());
            bytes.extend_from_slice(&1u64.to_le_bytes());
        }
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.push(0);
        let mut reader = std::io::Cursor::new(bytes);
        assert!(skip_value(&mut reader, 9).is_err());
    }

    #[test]
    fn rejects_non_gguf_and_unsupported_versions() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let bad = root.join("bad.gguf");
        fs::write(&bad, b"not a gguf file at all").unwrap();
        assert!(parse_gguf(&bad).is_err());
        let version = root.join("version.gguf");
        let mut file = File::create(&version).unwrap();
        file.write_all(b"GGUF").unwrap();
        file.write_all(&1u32.to_le_bytes()).unwrap();
        file.write_all(&1u64.to_le_bytes()).unwrap();
        file.write_all(&0u64.to_le_bytes()).unwrap();
        assert!(parse_gguf(&version).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imports_model_and_persists_registry() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.gguf");
        fixture(&source);
        let record = import(&root, source.to_str().unwrap(), None).unwrap();
        assert_eq!(record.architecture, "llama");
        assert!(Path::new(&record.path).is_file());
        assert_eq!(list(&root).unwrap().len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_wrong_extension_before_copying() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let source = root.join("model.bin");
        fs::write(&source, b"GGUF").unwrap();
        assert!(import(&root, source.to_str().unwrap(), None).is_err());
        assert!(!root.join("models").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
