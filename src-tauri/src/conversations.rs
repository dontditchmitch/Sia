use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

pub const CONVERSATION_SCHEMA_VERSION: u32 = 1;

fn default_backend() -> String {
    "gguf".to_owned()
}
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub created_at: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub schema_version: u32,
    pub id: String,
    pub model_id: String,
    pub model_name: String,
    #[serde(default = "default_backend")]
    pub backend: String,
    #[serde(default)]
    pub adapter_id: Option<String>,
    pub title: String,
    pub created_at: u128,
    pub updated_at: u128,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    pub id: String,
    pub model_id: String,
    pub model_name: String,
    pub backend: String,
    pub adapter_id: Option<String>,
    pub title: String,
    pub created_at: u128,
    pub updated_at: u128,
    pub message_count: usize,
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn root(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve Sia application data: {e}"))?;
    let path = base.join("conversations");
    fs::create_dir_all(&path)
        .map_err(|e| format!("Could not initialize conversations folder: {e}"))?;
    Ok(path)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn file_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) {
        return Err("Invalid conversation identifier.".to_owned());
    }
    Ok(root.join(format!("{id}.json")))
}

fn validate(conversation: &Conversation) -> Result<(), String> {
    if conversation.schema_version != CONVERSATION_SCHEMA_VERSION
        || !valid_id(&conversation.id)
        || conversation.model_id.is_empty()
        || conversation.model_id.len() > 200
        || conversation.model_name.trim().is_empty()
        || !matches!(conversation.backend.as_str(), "gguf" | "huggingface")
        || (conversation.backend == "gguf" && conversation.adapter_id.is_some())
        || (conversation.backend == "huggingface"
            && conversation
                .adapter_id
                .as_deref()
                .map(str::is_empty)
                .unwrap_or(true))
        || conversation.model_name.len() > 200
        || conversation.title.len() > 200
        || conversation.messages.len() > 100_000
        || conversation
            .messages
            .iter()
            .any(|m| !matches!(m.role.as_str(), "user" | "assistant") || m.content.len() > 65_536)
    {
        return Err("Conversation contains unsupported schema or message data.".to_owned());
    }
    Ok(())
}

fn write_atomic(path: &Path, conversation: &Conversation) -> Result<(), String> {
    validate(conversation)?;
    let bytes = serde_json::to_vec_pretty(conversation)
        .map_err(|e| format!("Could not serialize conversation: {e}"))?;
    let parent = path
        .parent()
        .ok_or("Conversation path has no parent directory.")?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Could not initialize conversation folder: {e}"))?;
    let temp = parent.join(format!(
        ".conversation-{}-{}.tmp",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| format!("Could not create temporary conversation file: {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Could not write conversation: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("Could not flush conversation: {e}"))?;
        let backup = path.with_extension("json.bak");
        if path.exists() {
            if backup.exists() {
                fs::remove_file(&backup)
                    .map_err(|e| format!("Could not rotate conversation backup: {e}"))?;
            }
            fs::rename(path, &backup)
                .map_err(|e| format!("Could not preserve previous conversation: {e}"))?;
        }
        if let Err(error) = fs::rename(&temp, path) {
            if backup.exists() {
                let _ = fs::rename(&backup, path);
            }
            return Err(format!("Could not finalize conversation: {error}"));
        }
        Ok(())
    })();
    if temp.exists() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn read_conversation(path: &Path) -> Result<Conversation, String> {
    let backup = path.with_extension("json.bak");
    let mut last_error = "Conversation and backup files are missing.".to_owned();
    for source in [path.to_path_buf(), backup] {
        if !source.exists() {
            continue;
        }
        let parsed = fs::read(&source)
            .map_err(|e| format!("Could not read conversation file: {e}"))
            .and_then(|bytes| {
                serde_json::from_slice::<Conversation>(&bytes)
                    .map_err(|e| format!("Conversation file is invalid: {e}"))
            })
            .and_then(|value| validate(&value).map(|()| value));
        match parsed {
            Ok(value) => return Ok(value),
            Err(error) => last_error = error,
        }
    }
    Err(format!("Could not recover conversation: {last_error}"))
}

#[tauri::command]
pub fn create_conversation(
    app: AppHandle,
    model_id: String,
    model_name: String,
) -> Result<Conversation, String> {
    if model_id.is_empty()
        || model_id.len() > 200
        || model_name.trim().is_empty()
        || model_name.len() > 200
    {
        return Err("A valid model identity is required to create a conversation.".to_owned());
    }
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve Sia application data: {e}"))?;
    let models = crate::model::list(&app_data)?;
    let record = models
        .iter()
        .find(|item| item.id == model_id)
        .ok_or("The selected model is not in Sia's local model library.")?;
    if record.name != model_name {
        return Err("The selected model name does not match the local registry.".to_owned());
    }
    let timestamp = now_ms();
    let id = format!(
        "{timestamp}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    );
    let conversation = Conversation {
        schema_version: CONVERSATION_SCHEMA_VERSION,
        id: id.clone(),
        model_id,
        model_name,
        backend: "gguf".to_owned(),
        adapter_id: None,
        title: "New conversation".to_owned(),
        created_at: timestamp,
        updated_at: timestamp,
        messages: Vec::new(),
    };
    let path = file_path(&root(&app)?, &id)?;
    write_atomic(&path, &conversation)?;
    Ok(conversation)
}

#[tauri::command]
pub fn create_hf_conversation(
    app: AppHandle,
    base_model_id: String,
    adapter_id: String,
) -> Result<Conversation, String> {
    let models = crate::training::list_training_models(app.clone())?;
    let model = models
        .into_iter()
        .find(|item| item.id == base_model_id)
        .ok_or("The selected Hugging Face base model is not registered.")?;
    let adapters = crate::training::list_trained_adapters(app.clone())?;
    let adapter = adapters
        .into_iter()
        .find(|item| item.id == adapter_id && item.base_model_id == base_model_id)
        .ok_or("The selected adapter is unavailable or belongs to a different base model.")?;

    let timestamp = now_ms();
    let id = format!(
        "{timestamp}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    );
    let conversation = Conversation {
        schema_version: CONVERSATION_SCHEMA_VERSION,
        id: id.clone(),
        model_id: model.id,
        model_name: model.name,
        backend: "huggingface".to_owned(),
        adapter_id: Some(adapter.id),
        title: "New conversation".to_owned(),
        created_at: timestamp,
        updated_at: timestamp,
        messages: Vec::new(),
    };
    let path = file_path(&root(&app)?, &id)?;
    write_atomic(&path, &conversation)?;
    Ok(conversation)
}

#[tauri::command]
pub fn list_conversations(app: AppHandle) -> Result<Vec<ConversationSummary>, String> {
    let directory = root(&app)?;
    let entries =
        fs::read_dir(&directory).map_err(|e| format!("Could not list conversations: {e}"))?;
    let mut summaries = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("Could not read conversation directory: {e}"))?;
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or_default();
        if !name.ends_with(".json") && !name.ends_with(".json.bak") {
            continue;
        }
        let primary = if name.ends_with(".json.bak") {
            path.with_extension("")
        } else {
            path
        };
        if summaries.iter().any(|item: &ConversationSummary| {
            item.id
                == primary
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .unwrap_or_default()
        }) {
            continue;
        }
        let conversation = read_conversation(&primary)?;
        summaries.push(ConversationSummary {
            id: conversation.id,
            model_id: conversation.model_id,
            model_name: conversation.model_name,
            backend: conversation.backend,
            adapter_id: conversation.adapter_id,
            title: conversation.title,
            created_at: conversation.created_at,
            updated_at: conversation.updated_at,
            message_count: conversation.messages.len(),
        });
    }
    summaries.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(summaries)
}

#[tauri::command]
pub fn get_conversation(app: AppHandle, conversation_id: String) -> Result<Conversation, String> {
    let path = file_path(&root(&app)?, &conversation_id)?;
    read_conversation(&path)
}

pub fn load_for_inference(app: &AppHandle, id: &str) -> Result<Conversation, String> {
    let path = file_path(&root(app)?, id)?;
    read_conversation(&path)
}

pub fn append_turn(
    app: &AppHandle,
    id: &str,
    model_id: &str,
    user: &str,
    assistant: &str,
) -> Result<(), String> {
    if user.len() > 16_384 || assistant.len() > 65_536 {
        return Err("Conversation message exceeds the storage limit.".to_owned());
    }
    let path = file_path(&root(app)?, id)?;
    let mut conversation = read_conversation(&path)?;
    if conversation.model_id != model_id {
        return Err("This conversation belongs to a different model.".to_owned());
    }
    let timestamp = now_ms();
    if conversation.messages.is_empty() {
        let title: String = user
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(48)
            .collect();
        conversation.title = if title.is_empty() {
            "New conversation".to_owned()
        } else {
            title
        };
    }
    conversation.messages.push(ChatMessage {
        role: "user".to_owned(),
        content: user.to_owned(),
        created_at: timestamp,
    });
    conversation.messages.push(ChatMessage {
        role: "assistant".to_owned(),
        content: assistant.to_owned(),
        created_at: now_ms(),
    });
    conversation.updated_at = now_ms();
    write_atomic(&path, &conversation)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "sia-conversations-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn legacy_conversations_default_to_gguf_backend() {
        let value = Conversation {
            schema_version: CONVERSATION_SCHEMA_VERSION,
            id: "legacy-chat".into(),
            model_id: "model-legacy".into(),
            model_name: "Legacy model".into(),
            backend: "gguf".into(),
            adapter_id: None,
            title: "Legacy".into(),
            created_at: 1,
            updated_at: 1,
            messages: Vec::new(),
        };
        let mut json = serde_json::to_value(value).unwrap();
        let object = json.as_object_mut().unwrap();
        object.remove("backend");
        object.remove("adapterId");
        let restored: Conversation = serde_json::from_value(json).unwrap();
        assert_eq!(restored.backend, "gguf");
        assert_eq!(restored.adapter_id, None);
        assert!(validate(&restored).is_ok());
    }

    #[test]
    fn conversation_round_trip_and_title_update() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let id = format!("test-{}", NEXT_ID.fetch_add(1, Ordering::Relaxed));
        let mut value = Conversation {
            schema_version: CONVERSATION_SCHEMA_VERSION,
            id: id.clone(),
            model_id: "model-1".into(),
            model_name: "Tiny model".into(),
            backend: "gguf".into(),
            adapter_id: None,
            title: "New conversation".into(),
            created_at: now_ms(),
            updated_at: now_ms(),
            messages: Vec::new(),
        };
        let path = file_path(&root, &id).unwrap();
        write_atomic(&path, &value).unwrap();
        value.messages.push(ChatMessage {
            role: "user".into(),
            content: "Hello Sia".into(),
            created_at: now_ms(),
        });
        value.title = "Hello Sia".into();
        value.updated_at = now_ms();
        write_atomic(&path, &value).unwrap();
        assert_eq!(read_conversation(&path).unwrap(), value);
        assert!(path.with_extension("json.bak").is_file());
        fs::remove_file(&path).unwrap();
        assert_eq!(read_conversation(&path).unwrap().title, "New conversation");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_path_traversal_and_unknown_roles() {
        assert!(file_path(Path::new("/tmp"), "../settings").is_err());
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let value = Conversation {
            schema_version: CONVERSATION_SCHEMA_VERSION,
            id: "bad-role".into(),
            model_id: "m".into(),
            model_name: "Model".into(),
            backend: "gguf".into(),
            adapter_id: None,
            title: "Test".into(),
            created_at: 1,
            updated_at: 1,
            messages: vec![ChatMessage {
                role: "system".into(),
                content: "no".into(),
                created_at: 1,
            }],
        };
        let path = file_path(&root, "bad-role").unwrap();
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, bytes).unwrap();
        assert!(read_conversation(&path).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
