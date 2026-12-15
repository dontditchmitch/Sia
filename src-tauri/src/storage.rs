use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

pub const SETTINGS_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub schema_version: u32,
    pub resource_profile: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            resource_profile: "balanced".to_owned(),
        }
    }
}

impl AppSettings {
    pub fn validate(mut self) -> Result<Self, String> {
        if self.schema_version != SETTINGS_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported settings schema version {}.",
                self.schema_version
            ));
        }
        if !matches!(
            self.resource_profile.as_str(),
            "efficiency" | "balanced" | "performance"
        ) {
            return Err(
                "Resource profile must be efficiency, balanced, or performance.".to_owned(),
            );
        }
        self.resource_profile = self.resource_profile.to_ascii_lowercase();
        Ok(self)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageSnapshot {
    pub root: String,
    pub settings: String,
    pub models: String,
    pub datasets: String,
    pub training: String,
    pub conversations: String,
    pub checkpoints: String,
    pub logs: String,
    pub backups: String,
    pub directories_ready: bool,
    pub settings_recovered: bool,
    pub warning: Option<String>,
}

fn storage_paths(root: &Path) -> Vec<(&'static str, PathBuf)> {
    [
        "settings",
        "models",
        "datasets",
        "training",
        "conversations",
        "checkpoints",
        "logs",
        "backups",
    ]
    .into_iter()
    .map(|name| (name, root.join(name)))
    .collect()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("Settings path has no parent directory.")?;
    fs::create_dir_all(parent).map_err(|e| format!("Could not create settings directory: {e}"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = parent.join(format!(".settings-{}-{nonce}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| format!("Could not create temporary settings file: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("Could not write settings: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("Could not flush settings: {e}"))?;
        let backup = path.with_extension("json.bak");
        if path.exists() {
            fs::copy(path, &backup)
                .map_err(|e| format!("Could not back up previous settings: {e}"))?;
            fs::remove_file(path)
                .map_err(|e| format!("Could not replace previous settings: {e}"))?;
        }
        fs::rename(&temp, path).map_err(|e| format!("Could not finalize settings file: {e}"))?;
        Ok(())
    })();
    if temp.exists() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn load_settings(root: &Path) -> Result<(AppSettings, Option<String>), String> {
    let path = root.join("settings").join("settings.json");
    if !path.exists() {
        return Ok((AppSettings::default(), None));
    }
    let parsed = fs::read(&path)
        .map_err(|e| format!("Could not read settings: {e}"))
        .and_then(|bytes| {
            serde_json::from_slice::<AppSettings>(&bytes)
                .map_err(|e| format!("Settings file is invalid: {e}"))
        })
        .and_then(AppSettings::validate);
    match parsed {
        Ok(settings) => Ok((settings, None)),
        Err(primary_error) => {
            let backup = path.with_extension("json.bak");
            if backup.exists() {
                let recovered = fs::read(&backup)
                    .map_err(|e| {
                        format!("Settings are invalid ({primary_error}); backup read failed: {e}")
                    })
                    .and_then(|bytes| {
                        serde_json::from_slice::<AppSettings>(&bytes).map_err(|e| {
                            format!(
                                "Settings are invalid ({primary_error}); backup is invalid: {e}"
                            )
                        })
                    })
                    .and_then(AppSettings::validate);
                if let Ok(settings) = recovered {
                    return Ok((
                        settings,
                        Some(format!(
                            "Settings file was invalid and values were loaded from backup. Original error: {primary_error}"
                        )),
                    ));
                }
            }
            Ok((
                AppSettings::default(),
                Some(format!(
                    "Settings could not be loaded; safe defaults are active. The original file was preserved. Error: {primary_error}"
                )),
            ))
        }
    }
}

pub fn save_settings(root: &Path, settings: AppSettings) -> Result<AppSettings, String> {
    let settings = settings.validate()?;
    let bytes = serde_json::to_vec_pretty(&settings)
        .map_err(|e| format!("Could not serialize settings: {e}"))?;
    write_atomic(&root.join("settings").join("settings.json"), &bytes)?;
    Ok(settings)
}

pub fn snapshot(root: &Path) -> Result<StorageSnapshot, String> {
    let paths = storage_paths(root);
    for (_, path) in &paths {
        fs::create_dir_all(path)
            .map_err(|e| format!("Could not initialize {}: {e}", path.display()))?;
    }
    let (_, warning) = load_settings(root)?;
    let get = |name: &str| {
        paths
            .iter()
            .find(|(key, _)| *key == name)
            .unwrap()
            .1
            .display()
            .to_string()
    };
    Ok(StorageSnapshot {
        root: root.display().to_string(),
        settings: get("settings"),
        models: get("models"),
        datasets: get("datasets"),
        training: get("training"),
        conversations: get("conversations"),
        checkpoints: get("checkpoints"),
        logs: get("logs"),
        backups: get("backups"),
        directories_ready: true,
        settings_recovered: warning.is_some(),
        warning,
    })
}

fn app_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve Sia application-data directory: {e}"))
}

#[tauri::command]
pub fn get_app_settings(app: AppHandle) -> Result<AppSettings, String> {
    let root = app_root(&app)?;
    fs::create_dir_all(&root)
        .map_err(|e| format!("Could not initialize Sia data directory: {e}"))?;
    let (settings, _) = load_settings(&root)?;
    Ok(settings)
}

#[tauri::command]
pub fn save_app_settings(app: AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    let root = app_root(&app)?;
    save_settings(&root, settings)
}

#[tauri::command]
pub fn inspect_storage(app: AppHandle) -> Result<StorageSnapshot, String> {
    let root = app_root(&app)?;
    snapshot(&root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "sia-storage-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn settings_default_and_validation_are_stable() {
        assert_eq!(AppSettings::default().resource_profile, "balanced");
        assert!(AppSettings {
            resource_profile: "turbo".into(),
            ..AppSettings::default()
        }
        .validate()
        .is_err());
        assert!(AppSettings {
            schema_version: 99,
            ..AppSettings::default()
        }
        .validate()
        .is_err());
    }

    #[test]
    fn settings_round_trip_and_backup_recovery() {
        let root = temp_root();
        let first = AppSettings {
            resource_profile: "efficiency".into(),
            ..AppSettings::default()
        };
        save_settings(&root, first.clone()).unwrap();
        save_settings(
            &root,
            AppSettings {
                resource_profile: "performance".into(),
                ..AppSettings::default()
            },
        )
        .unwrap();
        fs::write(root.join("settings/settings.json"), b"{broken").unwrap();
        let (loaded, warning) = load_settings(&root).unwrap();
        assert_eq!(loaded, first);
        assert!(warning.is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn storage_snapshot_creates_separated_directories() {
        let root = temp_root();
        let status = snapshot(&root).unwrap();
        assert!(status.directories_ready);
        assert!(Path::new(&status.models).is_dir());
        assert!(Path::new(&status.training).is_dir());
        assert!(Path::new(&status.conversations).is_dir());
        fs::remove_dir_all(root).unwrap();
    }
}
