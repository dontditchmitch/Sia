use llama_rs::engine::{ChatEngine, Engine, EngineConfig};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State};

#[derive(Default)]
pub struct InferenceState(Arc<Mutex<Option<LoadedModel>>>);

struct LoadedModel {
    id: String,
    name: String,
    architecture: String,
    chat: ChatEngine,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub loaded: bool,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub architecture: Option<String>,
    pub backend: String,
    pub context_length: u32,
}

fn model_storage_root(app: &AppHandle) -> Result<PathBuf, String> {
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve Sia application data: {error}"))?;
    Ok(root.join("models"))
}

#[tauri::command]
pub async fn load_model(
    app: AppHandle,
    state: State<'_, InferenceState>,
    model_id: String,
) -> Result<ModelStatus, String> {
    let models_root = model_storage_root(&app)?;
    let registry = crate::model::list(
        models_root
            .parent()
            .ok_or("Invalid application data path.")?,
    )?;
    let record = registry
        .into_iter()
        .find(|item| item.id == model_id)
        .ok_or("The selected model is not in Sia's local model library.")?;
    let canonical_root = models_root
        .canonicalize()
        .map_err(|error| format!("Could not access Sia's local models folder: {error}"))?;
    let canonical_model = Path::new(&record.path)
        .canonicalize()
        .map_err(|error| format!("Could not access the imported model file: {error}"))?;
    if !canonical_model.starts_with(&canonical_root) || !canonical_model.is_file() {
        return Err("The model path is outside Sia's managed model storage.".to_owned());
    }

    let state = Arc::clone(&state.0);
    let name = record.name;
    let architecture = record.architecture;
    let id = record.id;
    let path = canonical_model;
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = state
            .lock()
            .map_err(|_| "The model state lock is unavailable.".to_owned())?;
        if guard.is_some() {
            return Err("Unload the current model before loading another.".to_owned());
        }
        let engine = Engine::load(EngineConfig {
            model_path: path.to_string_lossy().into_owned(),
            max_tokens: 128,
            max_context_len: Some(1024),
            use_gpu: false,
            ..Default::default()
        })
        .map_err(|error| format!("Model loading failed: {error}"))?;
        let chat = ChatEngine::new(
            engine,
            Some(
                "You are Sia, a helpful local AI assistant. Be clear, accurate, and concise."
                    .to_owned(),
            ),
        );
        let loaded = LoadedModel {
            id: id.clone(),
            name: name.clone(),
            architecture: architecture.clone(),
            chat,
        };
        *guard = Some(loaded);
        Ok(ModelStatus {
            loaded: true,
            model_id: Some(id),
            model_name: Some(name),
            architecture: Some(architecture),
            backend: "CPU".to_owned(),
            context_length: 1024,
        })
    })
    .await
    .map_err(|error| format!("Model-loading worker failed: {error}"))?
}

#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    state: State<'_, InferenceState>,
    conversation_id: String,
    message: String,
) -> Result<String, String> {
    let message = message.trim().to_owned();
    if message.is_empty() {
        return Err("Enter a message before sending.".to_owned());
    }
    if message.len() > 16_384 {
        return Err("Messages must be 16 KB or smaller.".to_owned());
    }
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = state
            .lock()
            .map_err(|_| "The model state lock is unavailable.".to_owned())?;
        let loaded = guard
            .as_mut()
            .ok_or("Load a model before sending a message.")?;
        let response = loaded
            .chat
            .chat(&message)
            .map_err(|error| format!("Generation failed: {error}"))?;
        crate::conversations::append_turn(&app, &conversation_id, &loaded.id, &message, &response)?;
        Ok(response)
    })
    .await
    .map_err(|error| format!("Inference worker failed: {error}"))?
}

#[tauri::command]
pub fn unload_model(state: State<'_, InferenceState>) -> Result<(), String> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "The model state lock is unavailable.".to_owned())?;
    *guard = None;
    Ok(())
}

#[tauri::command]
pub fn get_model_status(state: State<'_, InferenceState>) -> Result<ModelStatus, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "The model state lock is unavailable.".to_owned())?;
    Ok(match guard.as_ref() {
        Some(model) => ModelStatus {
            loaded: true,
            model_id: Some(model.id.clone()),
            model_name: Some(model.name.clone()),
            architecture: Some(model.architecture.clone()),
            backend: "CPU".to_owned(),
            context_length: 1024,
        },
        None => ModelStatus {
            loaded: false,
            model_id: None,
            model_name: None,
            architecture: None,
            backend: "None".to_owned(),
            context_length: 0,
        },
    })
}
