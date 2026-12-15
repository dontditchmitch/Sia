use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TEXT: usize = 65_536;
static NEXT: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    source_name: String,
    source_bytes: u64,
    conversation_count: usize,
    accepted_conversations: usize,
    accepted_messages: usize,
    skipped_messages: usize,
    warnings: Vec<String>,
    valid: bool,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    id: String,
    source_name: String,
    prepared_file: String,
    manifest_file: String,
    conversation_count: usize,
    message_count: usize,
    skipped_messages: usize,
    source_bytes: u64,
    prepared_bytes: u64,
    source_hash_fnv1a64: String,
    prepared_hash_fnv1a64: String,
    created_at: u128,
    integrity_valid: bool,
    integrity_message: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prepared {
    record: Record,
    warnings: Vec<String>,
}

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
fn root(app: &AppHandle) -> Result<PathBuf, String> {
    let p = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve application data: {e}"))?
        .join("datasets");
    for d in ["imports", "prepared", "manifests"] {
        fs::create_dir_all(p.join(d))
            .map_err(|e| format!("Could not initialize datasets/{d}: {e}"))?;
    }
    Ok(p)
}
fn read_source(path: &str) -> Result<(Vec<u8>, String), String> {
    let p = Path::new(path)
        .canonicalize()
        .map_err(|e| format!("Could not open source file: {e}"))?;
    let m = fs::metadata(&p).map_err(|e| format!("Could not inspect source: {e}"))?;
    if !m.is_file() || m.len() == 0 || m.len() > MAX_BYTES {
        return Err("Choose a regular JSON file between 1 byte and 64 MiB.".into());
    }
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("dataset.json")
        .to_owned();
    if !name.to_ascii_lowercase().ends_with(".json") {
        return Err("Only JSON conversation exports are supported.".into());
    }
    let b = fs::read(p).map_err(|e| format!("Could not read source file: {e}"))?;
    Ok((b, name))
}
fn checksum(b: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for x in b {
        h ^= u64::from(*x);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
fn atomic(path: &Path, b: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("Invalid dataset output path.")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = parent.join(format!(
        ".dataset-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        f.write_all(b).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if tmp.exists() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn normalize(root: &Value, name: &str, bytes: usize) -> Result<(Vec<Value>, Preview), String> {
    let list = if let Some(a) = root.as_array() {
        a.clone()
    } else if let Some(a) = root.get("conversations").and_then(Value::as_array) {
        a.clone()
    } else if root.get("messages").and_then(Value::as_array).is_some() {
        vec![root.clone()]
    } else {
        return Err("Unsupported JSON shape. Expected a conversation object, conversations array, or array of conversations.".into());
    };
    if list.is_empty() || list.len() > 100_000 {
        return Err("Dataset must contain 1 to 100,000 conversations.".into());
    }
    let mut ids = HashSet::new();
    let mut output = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped = 0;
    let mut accepted = 0;
    let mut total_messages = 0;
    for (i, c) in list.iter().enumerate() {
        let msgs = c
            .get("messages")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("Conversation {} has no messages array.", i + 1))?;
        if msgs.len() > 1_000_000 {
            return Err("Conversation exceeds one million messages.".into());
        }
        total_messages += msgs.len();
        let id = c
            .get("id")
            .or_else(|| c.get("conversationId"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("conversation-{}", i + 1));
        if !ids.insert(id.clone()) {
            return Err(format!("Duplicate conversation identifier: {id}."));
        }
        let mut clean = Vec::new();
        for (j, m) in msgs.iter().enumerate() {
            let role = m
                .get("role")
                .and_then(Value::as_str)
                .or_else(|| m.pointer("/author/role").and_then(Value::as_str))
                .ok_or_else(|| format!("Conversation {} message {} has no role.", i + 1, j + 1))?
                .to_ascii_lowercase();
            let v = m.get("content").or_else(|| m.get("text")).ok_or_else(|| {
                format!("Conversation {} message {} has no content.", i + 1, j + 1)
            })?;
            let text = match v {
                Value::String(s) => s.clone(),
                Value::Array(a) => a
                    .iter()
                    .filter_map(|p| p.as_str().or_else(|| p.get("text").and_then(Value::as_str)))
                    .collect::<Vec<_>>()
                    .join(""),
                Value::Object(o) => o
                    .get("text")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| {
                        o.get("parts").and_then(Value::as_array).map(|parts| {
                            parts
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join("")
                        })
                    })
                    .unwrap_or_default(),
                _ => {
                    return Err(format!(
                        "Conversation {} message {} has unsupported content.",
                        i + 1,
                        j + 1
                    ))
                }
            };
            if text.len() > MAX_TEXT {
                return Err(format!(
                    "Conversation {} message {} exceeds 64 KiB.",
                    i + 1,
                    j + 1
                ));
            }
            if !matches!(role.as_str(), "user" | "assistant") || text.trim().is_empty() {
                skipped += 1;
                continue;
            }
            clean.push(json!({"role":role,"content":text}));
        }
        if clean.iter().any(|m| m["role"] == "user")
            && clean.iter().any(|m| m["role"] == "assistant")
        {
            accepted += clean.len();
            output.push(json!({"schemaVersion":1,"conversationId":id,"messages":clean}));
        } else {
            skipped += clean.len();
            warnings.push(format!(
                "Conversation {} skipped: it needs both user and assistant messages.",
                i + 1
            ));
        }
    }
    if skipped > 0 {
        warnings.push(format!(
            "{skipped} non-training or empty messages were skipped."
        ));
    }
    if output.is_empty() {
        return Err(
            "No usable conversations. Each needs at least one user and one assistant message."
                .into(),
        );
    }
    let skipped_messages = total_messages.saturating_sub(accepted);
    let p = Preview {
        source_name: name.into(),
        source_bytes: bytes as u64,
        conversation_count: list.len(),
        accepted_conversations: output.len(),
        accepted_messages: accepted,
        skipped_messages,
        warnings,
        valid: true,
    };
    Ok((output, p))
}
fn validate(path: &str) -> Result<(Vec<u8>, String, Vec<Value>, Preview), String> {
    let (b, n) = read_source(path)?;
    let v: Value = serde_json::from_slice(&b).map_err(|e| format!("Invalid JSON: {e}"))?;
    let (c, p) = normalize(&v, &n, b.len())?;
    Ok((b, n, c, p))
}
#[tauri::command]
pub fn preview_dataset(source_path: String) -> Result<Preview, String> {
    let (_, _, _, p) = validate(&source_path)?;
    Ok(p)
}
#[tauri::command]
pub fn prepare_dataset(app: AppHandle, source_path: String) -> Result<Prepared, String> {
    let (source, name, items, p) = validate(&source_path)?;
    let base = root(&app)?;
    let id = format!("{}-{}", now(), NEXT.fetch_add(1, Ordering::Relaxed));
    let mut jsonl = Vec::new();
    for item in &items {
        serde_json::to_writer(&mut jsonl, item).map_err(|e| e.to_string())?;
        jsonl.push(b'\n');
    }
    let sh = checksum(&source);
    let ph = checksum(&jsonl);
    let created = now();
    let manifest = json!({"manifestSchemaVersion":1,"datasetId":id,"createdAt":created,"source":{"fileName":name,"byteLength":source.len(),"hashAlgorithm":"FNV-1a-64 (non-cryptographic)","hash":sh},"prepared":{"fileName":format!("{id}.jsonl"),"format":"jsonl","schemaVersion":1,"byteLength":jsonl.len(),"hashAlgorithm":"FNV-1a-64 (non-cryptographic)","hash":ph},"counts":{"sourceConversations":p.conversation_count,"preparedConversations":items.len(),"preparedMessages":p.accepted_messages,"skippedMessages":p.skipped_messages},"normalization":{"acceptedRoles":["user","assistant"],"messageOrderPreserved":true,"otherRoles":"skipped","trainingStarted":false},"warnings":p.warnings});
    let mb = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    let sp = base.join("imports").join(format!("{id}.json"));
    let pp = base.join("prepared").join(format!("{id}.jsonl"));
    let mp = base.join("manifests").join(format!("{id}.manifest.json"));
    atomic(&sp, &source)?;
    if let Err(e) = atomic(&pp, &jsonl) {
        let _ = fs::remove_file(&sp);
        return Err(e);
    }
    if let Err(e) = atomic(&mp, &mb) {
        let _ = fs::remove_file(&sp);
        let _ = fs::remove_file(&pp);
        return Err(e);
    }
    let r = Record {
        id,
        source_name: name,
        prepared_file: pp.to_string_lossy().into_owned(),
        manifest_file: mp.to_string_lossy().into_owned(),
        conversation_count: items.len(),
        message_count: p.accepted_messages,
        skipped_messages: p.skipped_messages,
        source_bytes: source.len() as u64,
        prepared_bytes: jsonl.len() as u64,
        source_hash_fnv1a64: sh,
        prepared_hash_fnv1a64: ph,
        created_at: created,
        integrity_valid: true,
        integrity_message: None,
    };
    Ok(Prepared {
        record: r,
        warnings: p.warnings,
    })
}
#[tauri::command]
pub fn list_datasets(app: AppHandle) -> Result<Vec<Record>, String> {
    let base = root(&app)?;
    let mut out = Vec::new();
    for e in fs::read_dir(base.join("manifests")).map_err(|e| e.to_string())? {
        let path = e.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let v: Value = serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Invalid dataset manifest: {e}"))?;
        let id = v["datasetId"]
            .as_str()
            .filter(|id| {
                !id.is_empty()
                    && id.len() <= 80
                    && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
            .ok_or("Manifest has an invalid dataset ID.")?
            .to_owned();
        let file = v
            .pointer("/prepared/fileName")
            .and_then(Value::as_str)
            .ok_or("Manifest missing prepared file.")?;
        if file != format!("{id}.jsonl") {
            return Err(format!(
                "Manifest prepared path is invalid for dataset {id}."
            ));
        }
        let prepared = base.join("prepared").join(file);
        let source_path = base.join("imports").join(format!("{id}.json"));
        let source_expected = v
            .pointer("/source/hash")
            .and_then(Value::as_str)
            .unwrap_or("");
        let prepared_expected = v
            .pointer("/prepared/hash")
            .and_then(Value::as_str)
            .unwrap_or("");
        let source_bytes = fs::read(&source_path).ok();
        let prepared_bytes = fs::read(&prepared).ok();
        let integrity_valid = source_bytes.as_ref().is_some_and(|bytes| {
            checksum(bytes) == source_expected
                && bytes.len() as u64
                    == v.pointer("/source/byteLength")
                        .and_then(Value::as_u64)
                        .unwrap_or(u64::MAX)
        }) && prepared_bytes.as_ref().is_some_and(|bytes| {
            checksum(bytes) == prepared_expected
                && bytes.len() as u64
                    == v.pointer("/prepared/byteLength")
                        .and_then(Value::as_u64)
                        .unwrap_or(u64::MAX)
        });
        let integrity_message = if integrity_valid {
            None
        } else {
            Some(
                "Source or prepared artifact is missing or does not match its manifest checksum."
                    .to_owned(),
            )
        };
        out.push(Record {
            id,
            source_name: v
                .pointer("/source/fileName")
                .and_then(Value::as_str)
                .unwrap_or("unknown.json")
                .into(),
            prepared_file: prepared.to_string_lossy().into_owned(),
            manifest_file: path.to_string_lossy().into_owned(),
            conversation_count: v
                .pointer("/counts/preparedConversations")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            message_count: v
                .pointer("/counts/preparedMessages")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            skipped_messages: v
                .pointer("/counts/skippedMessages")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            source_bytes: v
                .pointer("/source/byteLength")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            prepared_bytes: v
                .pointer("/prepared/byteLength")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            source_hash_fnv1a64: v
                .pointer("/source/hash")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            prepared_hash_fnv1a64: v
                .pointer("/prepared/hash")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            created_at: v["createdAt"].as_u64().unwrap_or(0) as u128,
            integrity_valid,
            integrity_message,
        });
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_sia_conversation_and_skips_system() {
        let v:Value=serde_json::from_str(r#"{"id":"a","messages":[{"role":"system","content":"s"},{"role":"user","content":"hi"},{"role":"assistant","content":"hello"}]}"#).unwrap();
        let (o, p) = normalize(&v, "x.json", 10).unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!(p.accepted_messages, 2);
        assert_eq!(p.skipped_messages, 1);
    }
    #[test]
    fn supports_array_and_text_parts() {
        let v:Value=serde_json::from_str(r#"[{"messages":[{"role":"user","content":[{"text":"hi"}]},{"role":"assistant","content":"hello"}]}]"#).unwrap();
        let (o, _) = normalize(&v, "x.json", 10).unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!(o[0]["messages"][0]["content"], "hi");
    }
    #[test]
    fn rejects_bad_shape_duplicate_ids_and_missing_roles() {
        assert!(normalize(&json!({"wrong":[]} ), "x", 1).is_err());
        let d = json!([{"id":"x","messages":[{"role":"user","content":"a"},{"role":"assistant","content":"b"}]},{"id":"x","messages":[{"role":"user","content":"a"},{"role":"assistant","content":"b"}]}]);
        assert!(normalize(&d, "x", 1).is_err());
        let one = json!({"messages":[{"role":"user","content":"a"}]});
        assert!(normalize(&one, "x", 1).is_err());
    }
    #[test]
    fn rejects_oversized_text_and_bad_json() {
        let big = "x".repeat(MAX_TEXT + 1);
        let v =
            json!({"messages":[{"role":"user","content":big},{"role":"assistant","content":"ok"}]});
        assert!(normalize(&v, "x", 1).is_err());
        assert!(serde_json::from_slice::<Value>(b"{").is_err());
    }
    #[test]
    fn checksum_stable() {
        assert_eq!(checksum(b"abc"), "e71fa2190541574b");
    }
}
