use harpia_core::{
    traits::{ChatTemplate, Tokenizer},
    types::{Message, Role},
};
use harpia_data::{
    pack::TokenizedSample,
    template::{loss_mask, JinjaChatTemplate, PLAIN},
    tokenize::HfTokenizer,
};
use harpia_train::{optim::Schedule, train_lora_sft, LoraConfig, LoraTrainConfig};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

// Saved plan schema is independent of any future training-engine checkpoint schema.
const PLAN_SCHEMA: u32 = 1;
const MAX_EPOCHS: u32 = 10;
const MAX_BATCH: u32 = 8;
const MAX_SEQUENCE: u32 = 2048;
static NEXT: AtomicU64 = AtomicU64::new(0);
static TRAINING_JOBS: OnceLock<Mutex<std::collections::HashMap<String, TrainingJobStatus>>> =
    OnceLock::new();
static TRAINING_CANCELS: OnceLock<Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>> =
    OnceLock::new();

fn training_jobs() -> &'static Mutex<std::collections::HashMap<String, TrainingJobStatus>> {
    TRAINING_JOBS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn training_cancels() -> &'static Mutex<std::collections::HashMap<String, Arc<AtomicBool>>> {
    TRAINING_CANCELS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingConfig {
    pub dataset_id: String,
    pub model_id: String,
    pub epochs: u32,
    pub batch_size: u32,
    pub sequence_length: u32,
    pub learning_rate: f64,
    pub checkpoint_every_steps: u32,
}

impl TrainingConfig {
    fn validate(&self) -> Result<(), String> {
        if !valid_id(&self.dataset_id) || !valid_id(&self.model_id) {
            return Err("Choose a valid dataset and imported model.".into());
        }
        if !(1..=MAX_EPOCHS).contains(&self.epochs) {
            return Err("Epochs must be between 1 and 10 in this planning milestone.".into());
        }
        if !(1..=MAX_BATCH).contains(&self.batch_size) {
            return Err("Batch size must be between 1 and 8.".into());
        }
        if !(128..=MAX_SEQUENCE).contains(&self.sequence_length)
            || !self.sequence_length.is_power_of_two()
        {
            return Err("Sequence length must be a power of two between 128 and 2048.".into());
        }
        if !self.learning_rate.is_finite() || !(0.000001..=0.01).contains(&self.learning_rate) {
            return Err("Learning rate must be between 0.000001 and 0.01.".into());
        }
        if !(1..=100_000).contains(&self.checkpoint_every_steps) {
            return Err("Checkpoint interval must be between 1 and 100,000 steps.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingPlan {
    pub schema_version: u32,
    pub id: String,
    pub created_at: u64,
    pub status: String,
    pub dataset_id: String,
    pub dataset_name: String,
    pub dataset_conversations: u64,
    pub dataset_messages: u64,
    pub model_id: String,
    pub model_name: String,
    pub model_architecture: String,
    pub model_bytes: u64,
    pub config: TrainingConfig,
    pub estimated_memory_bytes: u64,
    pub safe_memory_budget_bytes: u64,
    pub available_memory_bytes: u64,
    #[serde(default = "default_resource_profile")]
    pub resource_profile: String,
    pub likely_to_fit: bool,
    pub checkpoint_directory: String,
    pub checkpoint_retention: u32,
    pub checkpoint_strategy: String,
    pub execution_started: bool,
    pub progress_percent: u8,
    pub progress_stage: String,
    pub completed_preflight_steps: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingJobStatus {
    pub job_id: String,
    pub plan_id: String,
    pub status: String,
    pub epoch: u32,
    pub epochs: u32,
    pub step: usize,
    pub total_steps: usize,
    pub progress_percent: u8,
    pub loss: Option<f64>,
    pub output_directory: String,
    pub message: String,
}

fn set_job_status(job_id: &str, update: impl FnOnce(&mut TrainingJobStatus)) {
    if let Ok(mut jobs) = training_jobs().lock() {
        if let Some(status) = jobs.get_mut(job_id) {
            update(status);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelRegistry {
    schema_version: u32,
    models: Vec<ModelRecord>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelRecord {
    id: String,
    name: String,
    architecture: String,
    file_size_bytes: u64,
    path: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DatasetManifest {
    manifest_schema_version: u32,
    dataset_id: String,
    source: Artifact,
    prepared: Artifact,
    counts: DatasetCounts,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Artifact {
    file_name: String,
    byte_length: u64,
    hash: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DatasetCounts {
    prepared_conversations: u64,
    prepared_messages: u64,
}

fn default_resource_profile() -> String {
    "balanced".to_owned()
}

fn valid_profile(profile: &str) -> bool {
    matches!(profile, "efficiency" | "balanced" | "performance")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn app_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve Sia application-data directory: {e}"))
}
fn checksum(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("Training plan path has no parent.")?;
    fs::create_dir_all(parent).map_err(|e| format!("Could not create training directory: {e}"))?;
    let temp = parent.join(format!(
        ".training-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result: Result<(), String> = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| format!("Could not create temporary training plan: {e}"))?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temp, path).map_err(|e| format!("Could not publish training plan: {e}"))?;
        Ok(())
    })();
    if temp.exists() {
        let _ = fs::remove_file(temp);
    }
    result
}
fn verify_dataset(
    root: &Path,
    id: &str,
) -> Result<(String, u64, u64, Vec<PreparedConversation>), String> {
    let manifest_path = root
        .join("datasets/manifests")
        .join(format!("{id}.manifest.json"));
    let bytes = fs::read(&manifest_path)
        .map_err(|e| format!("Could not read selected dataset manifest: {e}"))?;
    let manifest: DatasetManifest = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Selected dataset manifest is invalid: {e}"))?;
    if manifest.manifest_schema_version != 1 || manifest.dataset_id != id {
        return Err("Selected dataset manifest has an unsupported schema or mismatched ID.".into());
    }
    if manifest.source.file_name.is_empty()
        || manifest.source.file_name.contains('/')
        || manifest.source.file_name.contains('\\')
    {
        return Err("Selected dataset source filename is invalid.".into());
    }
    if manifest.prepared.file_name != format!("{id}.jsonl") {
        return Err("Selected dataset prepared filename is invalid.".into());
    }
    let source_path = root.join("datasets/imports").join(format!("{id}.json"));
    let prepared_path = root
        .join("datasets/prepared")
        .join(&manifest.prepared.file_name);
    if manifest.prepared.byte_length == 0 {
        return Err("Selected prepared dataset is empty.".into());
    }
    let source_size = fs::metadata(&source_path)
        .map_err(|e| format!("Selected dataset source is missing: {e}"))?
        .len();
    if source_size != manifest.source.byte_length || source_size > 64 * 1024 * 1024 {
        return Err("Selected dataset source size is invalid or exceeds 64 MiB.".into());
    }
    let prepared_size = fs::metadata(&prepared_path)
        .map_err(|e| format!("Selected prepared dataset is missing: {e}"))?
        .len();
    if prepared_size != manifest.prepared.byte_length
        || prepared_size > MAX_PREPARED_DATASET_BYTES as u64
    {
        return Err("Selected prepared dataset size is invalid or exceeds 128 MiB.".into());
    }
    let source =
        fs::read(source_path).map_err(|e| format!("Selected dataset source is missing: {e}"))?;
    let prepared = fs::read(prepared_path)
        .map_err(|e| format!("Selected prepared dataset is missing: {e}"))?;
    if source.len() as u64 != manifest.source.byte_length
        || checksum(&source) != manifest.source.hash
    {
        return Err("Selected dataset source failed its manifest integrity check.".into());
    }
    if prepared.len() as u64 != manifest.prepared.byte_length
        || checksum(&prepared) != manifest.prepared.hash
    {
        return Err("Selected prepared dataset failed its manifest integrity check.".into());
    }
    if manifest.counts.prepared_conversations == 0 || manifest.counts.prepared_messages < 2 {
        return Err("Selected dataset contains no usable training conversations.".into());
    }
    let parsed = parse_prepared_jsonl(&prepared)?;
    let parsed_messages: usize = parsed.iter().map(|item| item.messages.len()).sum();
    if parsed.len() as u64 != manifest.counts.prepared_conversations
        || parsed_messages as u64 != manifest.counts.prepared_messages
    {
        return Err(
            "Prepared dataset conversation/message counts do not match its manifest.".into(),
        );
    }
    Ok((
        manifest.source.file_name,
        manifest.counts.prepared_conversations,
        manifest.counts.prepared_messages,
        parsed,
    ))
}
const MAX_PREPARED_DATASET_BYTES: usize = 128 * 1024 * 1024;
const MAX_PREPARED_LINE_BYTES: usize = 8 * 1024 * 1024;
const MAX_PREPARED_CONVERSATIONS: usize = 100_000;
const MAX_PREPARED_MESSAGES: usize = 1_000_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreparedConversation {
    schema_version: u32,
    conversation_id: String,
    messages: Vec<PreparedMessage>,
}

#[derive(Debug, Deserialize)]
struct PreparedMessage {
    role: String,
    content: String,
}

/// Parse Sia's normalized JSONL contract after its manifest checksum is verified.
/// This validates data shape only; tokenizer/template rendering is a later stage.
fn parse_prepared_jsonl(bytes: &[u8]) -> Result<Vec<PreparedConversation>, String> {
    if bytes.is_empty() || bytes.len() > MAX_PREPARED_DATASET_BYTES {
        return Err("Prepared dataset must be between 1 byte and 128 MiB.".into());
    }

    let mut conversations = Vec::new();
    let mut total_messages = 0usize;
    for (line_index, raw_line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.is_empty() {
            continue;
        }
        if line.len() > MAX_PREPARED_LINE_BYTES {
            return Err(format!(
                "Prepared dataset line {} exceeds 8 MiB.",
                line_index + 1
            ));
        }
        let text = std::str::from_utf8(line)
            .map_err(|e| format!("Prepared dataset line {} is not UTF-8: {e}", line_index + 1))?;
        let conversation: PreparedConversation = serde_json::from_str(text).map_err(|e| {
            format!(
                "Prepared dataset line {} is invalid JSON: {e}",
                line_index + 1
            )
        })?;
        if conversation.schema_version != 1 {
            return Err(format!(
                "Prepared dataset line {} uses an unsupported schema.",
                line_index + 1
            ));
        }
        if conversation.conversation_id.trim().is_empty()
            || conversation.conversation_id.len() > 256
            || conversation.conversation_id.chars().any(char::is_control)
        {
            return Err(format!(
                "Prepared dataset line {} has an invalid conversation ID.",
                line_index + 1
            ));
        }
        if conversation.messages.len() < 2 {
            return Err(format!(
                "Prepared dataset line {} needs at least two messages.",
                line_index + 1
            ));
        }

        let mut has_user = false;
        let mut has_assistant = false;
        for (message_index, message) in conversation.messages.iter().enumerate() {
            if !matches!(message.role.as_str(), "user" | "assistant") {
                return Err(format!(
                    "Prepared dataset line {} message {} has unsupported role '{}'.",
                    line_index + 1,
                    message_index + 1,
                    message.role
                ));
            }
            if message.content.trim().is_empty() || message.content.len() > 65_536 {
                return Err(format!(
                    "Prepared dataset line {} message {} must contain 1 to 65,536 bytes of text.",
                    line_index + 1,
                    message_index + 1
                ));
            }
            has_user |= message.role == "user";
            has_assistant |= message.role == "assistant";
        }
        if !has_user || !has_assistant {
            return Err(format!(
                "Prepared dataset line {} must contain both user and assistant messages.",
                line_index + 1
            ));
        }

        total_messages = total_messages
            .checked_add(conversation.messages.len())
            .ok_or("Prepared dataset message count overflowed.")?;
        if total_messages > MAX_PREPARED_MESSAGES {
            return Err("Prepared dataset exceeds one million messages.".into());
        }
        conversations.push(conversation);
        if conversations.len() > MAX_PREPARED_CONVERSATIONS {
            return Err("Prepared dataset exceeds 100,000 conversations.".into());
        }
    }
    if conversations.is_empty() {
        return Err("Prepared dataset contains no conversations.".into());
    }
    Ok(conversations)
}

const MAX_TOKENIZED_SAMPLES: usize = 50_000;
const MAX_TOKENIZED_TOKENS: usize = 8_000_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingDataPreview {
    pub dataset_id: String,
    pub model_path: String,
    pub conversations: usize,
    pub tokenized_samples: usize,
    pub skipped_without_targets: usize,
    pub truncated_samples: usize,
    pub total_tokens: usize,
    pub trainable_tokens: usize,
    pub sequence_length: usize,
    pub tokenizer_vocab_size: usize,
    pub template_source: String,
    pub warnings: Vec<String>,
}

/// Render each prepared conversation with the model's own tokenizer_config chat template,
/// then derive assistant-only token masks from the template's assistant byte spans.
fn tokenize_prepared_conversations(
    conversations: &[PreparedConversation],
    tokenizer: &HfTokenizer,
    template: &JinjaChatTemplate,
    sequence_length: usize,
) -> Result<(Vec<TokenizedSample>, usize, usize), String> {
    if !(128..=MAX_SEQUENCE as usize).contains(&sequence_length)
        || !sequence_length.is_power_of_two()
    {
        return Err("Sequence length must be a power of two between 128 and 2048.".into());
    }

    let mut samples = Vec::new();
    let mut skipped_without_targets = 0usize;
    let mut truncated_samples = 0usize;
    let mut total_tokens = 0usize;

    for conversation in conversations {
        let messages: Vec<Message> = conversation
            .messages
            .iter()
            .map(|message| {
                let role = match message.role.as_str() {
                    "user" => Role::User,
                    "assistant" => Role::Assistant,
                    _ => unreachable!("prepared JSONL parser rejects other roles"),
                };
                Message::new(role, message.content.clone())
            })
            .collect();

        let rendered = template.render_with_spans(&messages).map_err(|e| {
            format!(
                "Chat template failed for conversation '{}': {e}",
                conversation.conversation_id
            )
        })?;
        if rendered.assistant_spans.is_empty() {
            skipped_without_targets += 1;
            continue;
        }
        // Chat templates already emit model special tokens; do not add a second BOS/EOS layer.
        let encoding = tokenizer.encode(&rendered.text, false).map_err(|e| {
            format!(
                "Tokenizer failed for conversation '{}': {e}",
                conversation.conversation_id
            )
        })?;
        if encoding.ids.len() != encoding.offsets.len() {
            return Err("Tokenizer returned mismatched token and offset counts.".into());
        }
        let mut mask = loss_mask(&encoding.offsets, &rendered.assistant_spans);
        let mut ids = encoding.ids;
        if ids.len() > sequence_length {
            let start = ids.len() - sequence_length;
            ids = ids.split_off(start);
            mask = mask.split_off(start);
            truncated_samples += 1;
        }
        if ids.len() < 2 || mask.iter().skip(1).all(|target| !target) {
            skipped_without_targets += 1;
            continue;
        }
        total_tokens = total_tokens
            .checked_add(ids.len())
            .ok_or("Token count overflowed.")?;
        if total_tokens > MAX_TOKENIZED_TOKENS {
            return Err("Tokenized dataset exceeds the 8-million-token safety limit. Split the dataset or use fewer conversations.".into());
        }
        samples.push(TokenizedSample {
            ids,
            loss_mask: mask,
        });
        if samples.len() > MAX_TOKENIZED_SAMPLES {
            return Err("Tokenized dataset exceeds the 50,000-sample safety limit. Split the dataset before training.".into());
        }
    }
    if samples.is_empty() {
        return Err("No conversations contain assistant target tokens after applying the model chat template.".into());
    }
    Ok((samples, skipped_without_targets, truncated_samples))
}

#[tauri::command]
pub fn preview_training_data(
    app: AppHandle,
    dataset_id: String,
    model_path: String,
    sequence_length: u32,
) -> Result<TrainingDataPreview, String> {
    if !valid_id(&dataset_id) {
        return Err("Choose a valid prepared dataset.".into());
    }
    if !(128..=MAX_SEQUENCE).contains(&sequence_length) || !sequence_length.is_power_of_two() {
        return Err("Sequence length must be a power of two between 128 and 2048.".into());
    }

    let root = app_root(&app)?;
    let (_, _, _, conversations) = verify_dataset(&root, &dataset_id)?;

    // Reuse the same strict model-directory checks used by the model inspector.
    let inspection = inspect_training_model(model_path, "balanced".into())?;
    let model_dir = PathBuf::from(&inspection.path);
    let tokenizer_path = model_dir.join("tokenizer.json");
    let tokenizer = HfTokenizer::from_file(&tokenizer_path)
        .map_err(|e| format!("Could not load model tokenizer.json: {e}"))?;
    let template_path = model_dir.join("tokenizer_config.json");
    let template = JinjaChatTemplate::from_tokenizer_config(&template_path).map_err(|e| {
        format!("Model chat_template is missing or unsupported in tokenizer_config.json: {e}")
    })?;

    let (samples, skipped_without_targets, truncated_samples) = tokenize_prepared_conversations(
        &conversations,
        &tokenizer,
        &template,
        sequence_length as usize,
    )?;
    let total_tokens: usize = samples.iter().map(|sample| sample.ids.len()).sum();
    let trainable_tokens: usize = samples
        .iter()
        .map(|sample| {
            sample
                .loss_mask
                .iter()
                .skip(1)
                .filter(|target| **target)
                .count()
        })
        .sum();
    if trainable_tokens == 0 {
        return Err("The model template/tokenizer produced no trainable assistant tokens.".into());
    }
    let mut warnings = vec![
        "This previews tokenization only; no optimizer is started and no model weights are changed.".to_owned(),
        "Long conversations are truncated from the left to retain the most recent context and assistant target.".to_owned(),
        "Tokenizer and chat template are loaded from the selected model directory; no generic fallback template is used.".to_owned(),
    ];
    if truncated_samples > 0 {
        warnings.push(format!(
            "{truncated_samples} conversations were left-truncated to {sequence_length} tokens."
        ));
    }
    if skipped_without_targets > 0 {
        warnings.push(format!("{skipped_without_targets} conversations were skipped because no assistant target tokens remained."));
    }
    Ok(TrainingDataPreview {
        dataset_id,
        model_path: inspection.path,
        conversations: conversations.len(),
        tokenized_samples: samples.len(),
        skipped_without_targets,
        truncated_samples,
        total_tokens,
        trainable_tokens,
        sequence_length: sequence_length as usize,
        tokenizer_vocab_size: tokenizer.vocab_size(),
        template_source: "tokenizer_config.json:chat_template".into(),
        warnings,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingModelRecord {
    pub id: String,
    pub name: String,
    pub architecture: String,
    pub file_size_bytes: u64,
    pub path: String,
    pub registered_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrainingModelRegistry {
    schema_version: u32,
    models: Vec<TrainingModelRecord>,
}

fn training_model_registry(root: &Path) -> Result<TrainingModelRegistry, String> {
    let path = root.join("training/models.json");
    if !path.exists() {
        return Ok(TrainingModelRegistry {
            schema_version: 1,
            models: Vec::new(),
        });
    }
    let bytes =
        fs::read(path).map_err(|e| format!("Could not read training model registry: {e}"))?;
    let registry: TrainingModelRegistry = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Training model registry is invalid: {e}"))?;
    if registry.schema_version != 1 {
        return Err("Unsupported training model registry schema.".into());
    }
    Ok(registry)
}

fn verify_model(root: &Path, id: &str) -> Result<ModelRecord, String> {
    let registry = training_model_registry(root)?;
    let record = registry
        .models
        .into_iter()
        .find(|item| item.id == id)
        .ok_or("Selected base model is not registered in the Hugging Face training library.")?;
    let path = Path::new(&record.path)
        .canonicalize()
        .map_err(|e| format!("Registered training model directory is unavailable: {e}"))?;
    if !path.is_dir() || path.to_string_lossy() != record.path {
        return Err("Registered training model path changed or is no longer a directory.".into());
    }
    let inspection = inspect_training_model(record.path.clone(), "balanced".into())?;
    if inspection.tensor_bytes != record.file_size_bytes {
        return Err("Registered training model weights changed since registration; inspect and register the directory again.".into());
    }
    Ok(ModelRecord {
        id: record.id,
        name: record.name,
        architecture: record.architecture,
        file_size_bytes: record.file_size_bytes,
        path: record.path,
    })
}

#[tauri::command]
pub fn register_training_model(
    app: AppHandle,
    path: String,
    name: String,
    profile: String,
) -> Result<TrainingModelRecord, String> {
    let inspection = inspect_training_model(path, profile)?;
    let root = app_root(&app)?;
    let mut registry = training_model_registry(&root)?;
    let canonical_path = inspection.path.clone();
    if let Some(existing) = registry
        .models
        .iter()
        .find(|item| item.path == canonical_path)
    {
        return Ok(existing.clone());
    }
    let clean_name = name.trim();
    let display_name = if clean_name.is_empty() {
        Path::new(&canonical_path)
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("Hugging Face model")
            .to_owned()
    } else if clean_name.len() <= 120 && !clean_name.chars().any(char::is_control) {
        clean_name.to_owned()
    } else {
        return Err("Training model name must be 1 to 120 printable characters.".into());
    };
    let record = TrainingModelRecord {
        id: format!("hf-{}-{}", now(), NEXT.fetch_add(1, Ordering::Relaxed)),
        name: display_name,
        architecture: inspection.model_type,
        file_size_bytes: inspection.tensor_bytes,
        path: canonical_path,
        registered_at: now(),
    };
    registry.models.push(record.clone());
    let bytes = serde_json::to_vec_pretty(&registry).map_err(|e| e.to_string())?;
    write_atomic(&root.join("training/models.json"), &bytes)?;
    Ok(record)
}

#[tauri::command]
pub fn list_training_models(app: AppHandle) -> Result<Vec<TrainingModelRecord>, String> {
    let root = app_root(&app)?;
    let registry = training_model_registry(&root)?;
    let mut valid = Vec::new();
    for record in registry.models {
        let path = match Path::new(&record.path).canonicalize() {
            Ok(path) if path.is_dir() && path.to_string_lossy() == record.path => path,
            _ => continue,
        };
        let _ = path;
        if let Ok(inspection) = inspect_training_model(record.path.clone(), "balanced".into()) {
            if inspection.tensor_bytes == record.file_size_bytes {
                valid.push(record);
            }
        }
    }
    Ok(valid)
}
fn checkpoint_probe(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join("checkpoints");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not initialize checkpoint directory: {e}"))?;
    let probe = dir.join(format!(
        ".sia-checkpoint-probe-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result: Result<(), String> = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
            .map_err(|e| format!("Checkpoint directory is not writable: {e}"))?;
        file.write_all(b"Sia checkpoint preflight probe")
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();
    let _ = fs::remove_file(&probe);
    result?;
    Ok(dir)
}
fn estimate_memory(model_bytes: u64, batch: u32, sequence: u32) -> u64 {
    let model_gib = model_bytes as f64 / 1024_f64.powi(3);
    let base = model_gib * 4.5 + 1.0;
    let batch_factor = (batch as f64).sqrt();
    let sequence_factor = (sequence as f64 / 512.0).sqrt();
    ((base * batch_factor * sequence_factor) * 1024_f64.powi(3)) as u64
}

#[tauri::command]
pub fn create_training_plan(
    app: AppHandle,
    profile: String,
    config: TrainingConfig,
) -> Result<TrainingPlan, String> {
    config.validate()?;
    if !valid_profile(&profile) {
        return Err("Resource profile must be efficiency, balanced, or performance.".into());
    }
    let root = app_root(&app)?;
    let (dataset_name, conversations, messages, _) = verify_dataset(&root, &config.dataset_id)?;
    let model = verify_model(&root, &config.model_id)?;
    let resource = crate::resource::inspect(&profile);
    let estimated = estimate_memory(
        model.file_size_bytes,
        config.batch_size,
        config.sequence_length,
    );
    let fits = estimated <= resource.safe_memory_budget_bytes;
    let checkpoint_dir = checkpoint_probe(&root)?;
    let id = format!(
        "plan-{}-{}-{}",
        now(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let mut warnings = vec![
        "This plan is ready for the CPU LoRA SFT backend when its resource gate passes.".to_owned(),
        "Memory estimates are heuristic and cannot guarantee that training will fit.".to_owned(),
        "Harpia checkpoints optimizer/model state at epoch boundaries; the UI exposes cancellation between epochs.".to_owned(),
    ];
    if !fits {
        warnings.push("Estimated memory exceeds the current profile budget. Reduce model size, gradient accumulation, or sequence length before starting training.".to_owned());
    }
    let completed_preflight_steps = vec![
        "Dataset manifest, source, and prepared artifact integrity verified".to_owned(),
        "Imported model registry entry and managed model file verified".to_owned(),
        "Resource budget inspected".to_owned(),
        "Checkpoint directory write probe completed".to_owned(),
    ];
    let plan = TrainingPlan {
        schema_version: PLAN_SCHEMA,
        id: id.clone(),
        created_at: now(),
        status: if fits { "ready_to_train" } else { "blocked_by_resource_estimate" }.to_owned(),
        dataset_id: config.dataset_id.clone(),
        dataset_name,
        dataset_conversations: conversations,
        dataset_messages: messages,
        model_id: model.id,
        model_name: model.name,
        model_architecture: model.architecture,
        model_bytes: model.file_size_bytes,
        config,
        estimated_memory_bytes: estimated,
        safe_memory_budget_bytes: resource.safe_memory_budget_bytes,
        available_memory_bytes: resource.available_memory_bytes,
        resource_profile: profile,
        likely_to_fit: fits,
        checkpoint_directory: checkpoint_dir.to_string_lossy().into_owned(),
        checkpoint_retention: 2,
        checkpoint_strategy: "Harpia LoRA SFT writes resumable state under the run checkpoint directory at epoch boundaries; Sia retains the run directory and resumes from the last valid epoch checkpoint.".to_owned(),
        execution_started: false,
        progress_percent: 0,
        progress_stage: "Preflight complete; ready for CPU LoRA training".to_owned(),
        completed_preflight_steps,
        warnings,
    };
    let dir = root.join("training/plans");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not initialize training plan storage: {e}"))?;
    let bytes = serde_json::to_vec_pretty(&plan).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(format!("{id}.json")), &bytes)?;
    Ok(plan)
}

fn load_training_plan(root: &Path, plan_id: &str) -> Result<TrainingPlan, String> {
    if !valid_id(plan_id) {
        return Err("Invalid training plan ID.".into());
    }
    let path = root.join("training/plans").join(format!("{plan_id}.json"));
    let bytes = fs::read(&path).map_err(|e| format!("Could not read training plan: {e}"))?;
    let plan: TrainingPlan =
        serde_json::from_slice(&bytes).map_err(|e| format!("Training plan is invalid: {e}"))?;
    if plan.schema_version != PLAN_SCHEMA || plan.id != plan_id {
        return Err("Training plan has an unsupported schema or mismatched ID.".into());
    }
    Ok(plan)
}

fn save_training_plan(root: &Path, plan: &TrainingPlan) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(plan).map_err(|e| e.to_string())?;
    write_atomic(
        &root
            .join("training/plans")
            .join(format!("{}.json", plan.id)),
        &bytes,
    )
}

fn prepare_training_samples(
    root: &Path,
    plan: &TrainingPlan,
) -> Result<(PathBuf, Vec<TokenizedSample>), String> {
    let (_, _, _, conversations) = verify_dataset(root, &plan.dataset_id)?;
    let model = verify_model(root, &plan.model_id)?;
    let inspection = inspect_training_model(model.path.clone(), "balanced".into())?;
    let current_resources = crate::resource::inspect(&plan.resource_profile);
    if !plan.likely_to_fit
        || plan.estimated_memory_bytes > current_resources.safe_memory_budget_bytes
    {
        return Err(
            "Training was blocked by the conservative resource gate or currently available memory. Reduce model size, gradient accumulation, or sequence length before starting.".into(),
        );
    }
    let model_dir = PathBuf::from(&inspection.path);
    let tokenizer = HfTokenizer::from_file(model_dir.join("tokenizer.json"))
        .map_err(|e| format!("Could not load training tokenizer: {e}"))?;
    let template =
        JinjaChatTemplate::from_tokenizer_config(&model_dir.join("tokenizer_config.json"))
            .map_err(|e| format!("Could not load model chat template: {e}"))?;
    let (samples, _, _) = tokenize_prepared_conversations(
        &conversations,
        &tokenizer,
        &template,
        plan.config.sequence_length as usize,
    )?;
    Ok((model_dir, samples))
}

fn verify_training_artifacts(out: &Path) -> Result<(), String> {
    for name in [
        "adapter_model.safetensors",
        "adapter_config.json",
        "train.json",
    ] {
        let path = out.join(name);
        let meta = fs::metadata(&path)
            .map_err(|e| format!("Training finished without required artifact {name}: {e}"))?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(format!(
                "Training finished with an invalid required artifact: {name}."
            ));
        }
    }
    Ok(())
}

fn run_training_job(
    job_id: String,
    root: PathBuf,
    mut plan: TrainingPlan,
    cancel: Arc<AtomicBool>,
) {
    let output = root.join("training/runs").join(&plan.id);
    let result: Result<String, String> = (|| {
        fs::create_dir_all(&output)
            .map_err(|e| format!("Could not create training run directory: {e}"))?;
        set_job_status(&job_id, |status| {
            status.status = "preparing".into();
            status.message =
                "Revalidating dataset, model, tokenizer, chat template, and resource budget."
                    .into();
        });
        plan.execution_started = true;
        plan.status = "training".into();
        plan.progress_percent = 0;
        plan.progress_stage = "Preparing tokenized assistant-masked samples".into();
        plan.warnings.retain(|w| !w.contains("No training process"));
        save_training_plan(&root, &plan)?;

        let (model_dir, samples) = prepare_training_samples(&root, &plan)?;
        if samples.is_empty() {
            return Err("Training dataset produced no usable samples.".into());
        }

        let steps_per_epoch = samples.len().div_ceil(plan.config.batch_size as usize);
        let total_steps = steps_per_epoch * plan.config.epochs as usize;
        set_job_status(&job_id, |status| {
            status.status = "running".into();
            status.total_steps = total_steps;
            status.message = format!(
                "Training {} samples on CPU with Harpia LoRA SFT.",
                samples.len()
            );
        });

        for epoch in 1..=plan.config.epochs {
            if cancel.load(Ordering::Acquire) {
                plan.status = "cancelled".into();
                plan.progress_stage = format!("Cancelled before epoch {epoch}");
                plan.warnings.push("Cancellation is honored between Harpia epoch checkpoints; the last completed epoch remains resumable.".into());
                save_training_plan(&root, &plan)?;
                return Ok(
                    "Training cancelled before the next epoch; the last checkpoint is resumable."
                        .into(),
                );
            }

            let cfg = LoraTrainConfig {
                lora: LoraConfig::default(),
                epochs: plan.config.epochs as usize,
                grad_accum: plan.config.batch_size as usize,
                lr: plan.config.learning_rate,
                weight_decay: 0.0,
                warmup_ratio: 0.03,
                schedule: Schedule::Cosine,
                grad_clip: 1.0,
                max_len: plan.config.sequence_length as usize,
                seed: 42,
                save_merged: false,
                beta: 0.1,
                resume: true,
                stop_after: Some(epoch as usize),
            };
            let job_id_for_callback = job_id.clone();
            let report = train_lora_sft(
                &model_dir,
                &output,
                &cfg,
                &samples,
                move |step, _total, loss| {
                    let completed = step;
                    let percent = ((completed as f64 / total_steps.max(1) as f64) * 100.0)
                        .round()
                        .min(100.0) as u8;
                    set_job_status(&job_id_for_callback, |status| {
                        status.epoch = epoch;
                        status.step = completed;
                        status.total_steps = total_steps;
                        status.progress_percent = percent;
                        status.loss = Some(loss);
                        status.status = "running".into();
                        status.message =
                            format!("Epoch {epoch}/{} · loss {loss:.5}", status.epochs);
                    });
                },
            )
            .map_err(|e| format!("Harpia LoRA training failed in epoch {epoch}: {e}"))?;

            if let Some(loss) = report.losses.last().copied() {
                plan.progress_percent =
                    (((epoch as f64) / plan.config.epochs as f64) * 100.0).round() as u8;
                plan.progress_stage = format!("Completed epoch {epoch}/{}", plan.config.epochs);
                set_job_status(&job_id, |status| {
                    status.epoch = epoch;
                    status.step = report.steps;
                    status.loss = Some(loss);
                    status.progress_percent = plan.progress_percent;
                    status.message = format!(
                        "Checkpoint saved after epoch {epoch}/{}, latest loss {loss:.5}.",
                        plan.config.epochs
                    );
                });
            }
            save_training_plan(&root, &plan)?;

            if cancel.load(Ordering::Acquire) {
                plan.status = "cancelled".into();
                plan.progress_stage = format!("Cancelled after epoch {epoch}; checkpoint retained");
                plan.warnings.push(
                    "The completed epoch checkpoint can be resumed by starting this plan again."
                        .into(),
                );
                save_training_plan(&root, &plan)?;
                return Ok("Training cancelled after a completed epoch checkpoint.".into());
            }
        }

        verify_training_artifacts(&output)?;
        plan.status = "completed".into();
        plan.progress_percent = 100;
        plan.progress_stage = "LoRA adapter exported successfully".into();
        plan.warnings
            .push(format!("Adapter output: {}", output.display()));
        save_training_plan(&root, &plan)?;
        Ok(format!(
            "Training completed. Adapter output: {}",
            output.display()
        ))
    })();

    match result {
        Ok(message) => set_job_status(&job_id, |status| {
            if status.status != "cancelled" {
                status.status = if message.starts_with("Training completed") {
                    "completed".into()
                } else {
                    "cancelled".into()
                };
            }
            status.message = message;
        }),
        Err(error) => {
            plan.status = "failed".into();
            plan.progress_stage = "Training failed".into();
            plan.warnings.push(error.clone());
            let _ = save_training_plan(&root, &plan);
            set_job_status(&job_id, |status| {
                status.status = "failed".into();
                status.message = error;
            });
        }
    }

    if let Ok(mut cancels) = training_cancels().lock() {
        cancels.remove(&job_id);
    }
}

#[tauri::command]
pub fn start_training(app: AppHandle, plan_id: String) -> Result<TrainingJobStatus, String> {
    let root = app_root(&app)?;
    let plan = load_training_plan(&root, &plan_id)?;
    if !plan.likely_to_fit {
        return Err("Training plan is blocked by the resource estimate.".into());
    }
    if !matches!(
        plan.status.as_str(),
        "ready_to_train" | "cancelled" | "failed" | "training"
    ) {
        return Err(format!(
            "Training plan cannot be started from status '{}'.",
            plan.status
        ));
    }

    if let Ok(jobs) = training_jobs().lock() {
        if jobs
            .values()
            .any(|job| matches!(job.status.as_str(), "preparing" | "running"))
        {
            return Err("Another training job is already running. Finish or cancel it before starting another.".into());
        }
    }

    let job_id = format!("job-{}-{}", now(), NEXT.fetch_add(1, Ordering::Relaxed));
    let output_directory = root.join("training/runs").join(&plan.id);
    let initial = TrainingJobStatus {
        job_id: job_id.clone(),
        plan_id: plan.id.clone(),
        status: "queued".into(),
        epoch: 0,
        epochs: plan.config.epochs,
        step: 0,
        total_steps: 0,
        progress_percent: plan.progress_percent,
        loss: None,
        output_directory: output_directory.to_string_lossy().into_owned(),
        message: "Training job queued.".into(),
    };
    let cancel = Arc::new(AtomicBool::new(false));
    training_jobs()
        .lock()
        .map_err(|_| "Training job state is unavailable.".to_owned())?
        .insert(job_id.clone(), initial.clone());
    training_cancels()
        .lock()
        .map_err(|_| "Training cancellation state is unavailable.".to_owned())?
        .insert(job_id.clone(), cancel.clone());

    thread::spawn(move || run_training_job(job_id, root, plan, cancel));
    Ok(initial)
}

#[tauri::command]
pub fn get_training_job(job_id: String) -> Result<TrainingJobStatus, String> {
    let jobs = training_jobs()
        .lock()
        .map_err(|_| "Training job state is unavailable.".to_owned())?;
    jobs.get(&job_id)
        .cloned()
        .ok_or("Training job was not found in this Sia process.".into())
}

#[tauri::command]
pub fn cancel_training(job_id: String) -> Result<TrainingJobStatus, String> {
    let cancel = training_cancels()
        .lock()
        .map_err(|_| "Training cancellation state is unavailable.".to_owned())?
        .get(&job_id)
        .cloned()
        .ok_or("Training job is not running in this Sia process.".to_owned())?;
    cancel.store(true, Ordering::Release);
    let status = get_training_job(job_id)?;
    set_job_status(&status.job_id, |job| {
        job.message =
            "Cancellation requested; Sia will stop between Harpia epoch checkpoints.".into();
    });
    get_training_job(status.job_id)
}

#[tauri::command]
pub fn list_training_plans(app: AppHandle) -> Result<Vec<TrainingPlan>, String> {
    let root = app_root(&app)?;
    let dir = root.join("training/plans");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut plans = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let plan: TrainingPlan = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Training plan {} is invalid: {e}", path.display()))?;
        if plan.schema_version != PLAN_SCHEMA
            || !valid_id(&plan.id)
            || path.file_stem().and_then(|v| v.to_str()) != Some(&plan.id)
        {
            return Err(format!(
                "Training plan {} has invalid identity or schema.",
                path.display()
            ));
        }
        plans.push(plan);
    }
    plans.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(plans)
}

fn has_valid_adapter_artifacts(directory: &Path) -> bool {
    // Canonicalize the parent as well as each artifact. Windows canonicalize()
    // may add an extended-length prefix (\\?\\), so comparing against the
    // caller's non-canonical temp/app path incorrectly rejects valid files.
    let canonical_directory = match directory.canonicalize() {
        Ok(path) if path.is_dir() => path,
        _ => return false,
    };

    [
        "adapter_config.json",
        "adapter_model.safetensors",
        "train.json",
    ]
    .iter()
    .all(|name| {
        let path = match canonical_directory.join(name).canonicalize() {
            Ok(path) if path.starts_with(&canonical_directory) => path,
            _ => return false,
        };
        fs::metadata(path)
            .map(|metadata| metadata.is_file() && metadata.len() > 0)
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod adapter_discovery_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn adapter_discovery_requires_all_nonempty_artifacts_inside_run_directory() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sia-adapter-discovery-{stamp}"));
        fs::create_dir_all(&root).unwrap();
        assert!(!has_valid_adapter_artifacts(&root));

        for name in [
            "adapter_config.json",
            "adapter_model.safetensors",
            "train.json",
        ] {
            fs::write(root.join(name), b"valid").unwrap();
        }
        assert!(has_valid_adapter_artifacts(&root));

        fs::write(root.join("train.json"), b"").unwrap();
        assert!(!has_valid_adapter_artifacts(&root));
        fs::remove_dir_all(root).unwrap();
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainedAdapterRecord {
    pub id: String,
    pub plan_id: String,
    pub name: String,
    pub base_model_id: String,
    pub base_model_name: String,
    pub architecture: String,
    pub adapter_directory: String,
    pub plan_created_at: u64,
}

#[tauri::command]
pub fn list_trained_adapters(app: AppHandle) -> Result<Vec<TrainedAdapterRecord>, String> {
    let root = app_root(&app)?;
    let runs_root = root.join("training/runs");
    if !runs_root.exists() {
        return Ok(Vec::new());
    }
    let canonical_runs_root = runs_root
        .canonicalize()
        .map_err(|error| format!("Could not resolve training runs directory: {error}"))?;
    let plans = list_training_plans(app)?;
    let mut adapters = Vec::new();

    for plan in plans.into_iter().filter(|plan| plan.status == "completed") {
        let output = runs_root.join(&plan.id);
        let canonical_output = match output.canonicalize() {
            Ok(path) if path.starts_with(&canonical_runs_root) && path.is_dir() => path,
            _ => continue,
        };
        if !has_valid_adapter_artifacts(&canonical_output) {
            continue;
        }
        adapters.push(TrainedAdapterRecord {
            id: plan.id.clone(),
            plan_id: plan.id,
            name: format!("{} · fine-tuned", plan.model_name),
            base_model_id: plan.model_id,
            base_model_name: plan.model_name,
            architecture: plan.model_architecture,
            adapter_directory: canonical_output.to_string_lossy().into_owned(),
            plan_created_at: plan.created_at,
        });
    }
    adapters.sort_by(|a, b| b.plan_created_at.cmp(&a.plan_created_at));
    Ok(adapters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_training_plans_default_to_balanced_resource_profile() {
        let plan = TrainingPlan {
            schema_version: PLAN_SCHEMA,
            id: "plan-1".into(),
            created_at: 1,
            status: "ready_to_train".into(),
            dataset_id: "dataset-1".into(),
            dataset_name: "Dataset".into(),
            dataset_conversations: 1,
            dataset_messages: 2,
            model_id: "model-1".into(),
            model_name: "Model".into(),
            model_architecture: "llama".into(),
            model_bytes: 1024,
            config: TrainingConfig {
                dataset_id: "dataset-1".into(),
                model_id: "model-1".into(),
                epochs: 1,
                batch_size: 1,
                sequence_length: 128,
                learning_rate: 0.0002,
                checkpoint_every_steps: 100,
            },
            estimated_memory_bytes: 2048,
            safe_memory_budget_bytes: 4096,
            available_memory_bytes: 8192,
            resource_profile: "performance".into(),
            likely_to_fit: true,
            checkpoint_directory: "checkpoints".into(),
            checkpoint_retention: 2,
            checkpoint_strategy: "epoch".into(),
            execution_started: false,
            progress_percent: 0,
            progress_stage: "ready".into(),
            completed_preflight_steps: Vec::new(),
            warnings: Vec::new(),
        };
        let mut value = serde_json::to_value(plan).unwrap();
        value.as_object_mut().unwrap().remove("resourceProfile");
        let restored: TrainingPlan = serde_json::from_value(value).unwrap();
        assert_eq!(restored.resource_profile, "balanced");
    }

    #[test]
    fn training_job_status_serializes_for_frontend_polling() {
        let status = TrainingJobStatus {
            job_id: "job-1".into(),
            plan_id: "plan-1".into(),
            status: "running".into(),
            epoch: 1,
            epochs: 2,
            step: 3,
            total_steps: 10,
            progress_percent: 30,
            loss: Some(1.25),
            output_directory: "training/runs/plan-1".into(),
            message: "running".into(),
        };
        let value = serde_json::to_value(status).unwrap();
        assert_eq!(value["progressPercent"], 30);
        assert_eq!(value["loss"], 1.25);
    }

    #[test]
    fn validates_training_configuration_bounds() {
        let config = TrainingConfig {
            dataset_id: "dataset-1".into(),
            model_id: "model-1".into(),
            epochs: 2,
            batch_size: 1,
            sequence_length: 512,
            learning_rate: 0.0002,
            checkpoint_every_steps: 100,
        };
        assert!(config.validate().is_ok());
        let mut bad = config.clone();
        bad.sequence_length = 300;
        assert!(bad.validate().is_err());
        let mut bad = config.clone();
        bad.learning_rate = f64::NAN;
        assert!(bad.validate().is_err());
        let mut bad = config;
        bad.epochs = 11;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn memory_estimate_grows_with_batch_and_sequence() {
        let base = estimate_memory(512 * 1024 * 1024, 1, 512);
        assert!(estimate_memory(512 * 1024 * 1024, 2, 512) > base);
        assert!(estimate_memory(512 * 1024 * 1024, 1, 1024) > base);
    }

    #[test]
    fn checkpoint_preflight_probe_is_removed() {
        let root = std::env::temp_dir().join(format!("sia-training-probe-{}", now()));
        let directory = checkpoint_probe(&root).unwrap();
        assert!(directory.is_dir());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dataset_preflight_detects_artifact_tampering() {
        let root = std::env::temp_dir().join(format!("sia-training-dataset-{}", now()));
        for folder in [
            "datasets/manifests",
            "datasets/imports",
            "datasets/prepared",
        ] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let source = br#"{"messages":[]}"#;
        let prepared = br#"{"schemaVersion":1,"conversationId":"dataset-1","messages":[{"role":"user","content":"Hello"},{"role":"assistant","content":"Hi"}]}"#;
        fs::write(root.join("datasets/imports/dataset-1.json"), source).unwrap();
        fs::write(root.join("datasets/prepared/dataset-1.jsonl"), prepared).unwrap();
        let manifest = serde_json::json!({
            "manifestSchemaVersion": 1,
            "datasetId": "dataset-1",
            "source": {"fileName":"source.json","byteLength":source.len(),"hash":checksum(source)},
            "prepared": {"fileName":"dataset-1.jsonl","byteLength":prepared.len(),"hash":checksum(prepared)},
            "counts": {"preparedConversations":1,"preparedMessages":2}
        });
        fs::write(
            root.join("datasets/manifests/dataset-1.manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        assert!(verify_dataset(&root, "dataset-1").is_ok());
        fs::write(root.join("datasets/prepared/dataset-1.jsonl"), b"tampered").unwrap();
        assert!(verify_dataset(&root, "dataset-1").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parses_prepared_jsonl_with_multiple_turns_and_records() {
        let first = br#"{"schemaVersion":1,"conversationId":"multi","messages":[{"role":"user","content":"Hi"},{"role":"assistant","content":"Hello"},{"role":"user","content":"Again?"},{"role":"assistant","content":"Again."}]}"#;
        let second = br#"{"schemaVersion":1,"conversationId":"second","messages":[{"role":"user","content":"Question"},{"role":"assistant","content":"Answer"}]}"#;
        let mut bytes = first.to_vec();
        bytes.push(b'\r');
        bytes.push(b'\n');
        bytes.extend_from_slice(second);
        let parsed = parse_prepared_jsonl(&bytes).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].messages.len(), 4);
        assert_eq!(parsed[1].conversation_id, "second");
    }

    #[test]
    fn rejects_prepared_jsonl_without_assistant_target() {
        let bytes = br#"{"schemaVersion":1,"conversationId":"user-only","messages":[{"role":"user","content":"Hi"},{"role":"user","content":"Again"}]}"#;
        assert!(parse_prepared_jsonl(bytes).is_err());
    }

    #[test]
    fn rejects_unsupported_prepared_message_roles() {
        let bytes = br#"{"schemaVersion":1,"conversationId":"tool","messages":[{"role":"user","content":"Hi"},{"role":"tool","content":"result"}]}"#;
        assert!(parse_prepared_jsonl(bytes).is_err());
    }

    #[test]
    fn rejects_empty_assistant_content_in_prepared_jsonl() {
        let bytes = br#"{"schemaVersion":1,"conversationId":"empty","messages":[{"role":"user","content":"Hi"},{"role":"assistant","content":" "}]}"#;
        assert!(parse_prepared_jsonl(bytes).is_err());
    }

    #[test]
    fn rejects_malformed_prepared_jsonl() {
        assert!(parse_prepared_jsonl(b"{not-json}").is_err());
        assert!(parse_prepared_jsonl(b"").is_err());
    }

    fn tiny_training_tokenizer() -> HfTokenizer {
        let json = r#"{
          "version": "1.0", "truncation": null, "padding": null,
          "added_tokens": [{"id": 0, "content": "[UNK]", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true}],
          "normalizer": {"type": "Lowercase"},
          "pre_tokenizer": {"type": "Whitespace"},
          "post_processor": null, "decoder": null,
          "model": {"type": "WordLevel", "vocab": {"[UNK]": 0, "question": 1, "answer": 2}, "unk_token": "[UNK]"}
        }"#;
        HfTokenizer::from_bytes(json.as_bytes()).unwrap()
    }

    #[test]
    fn tokenization_masks_assistant_spans_only() {
        let tokenizer = tiny_training_tokenizer();
        let template = JinjaChatTemplate::new(PLAIN, "", "").unwrap();
        let conversations = vec![PreparedConversation {
            schema_version: 1,
            conversation_id: "token-mask".into(),
            messages: vec![
                PreparedMessage {
                    role: "user".into(),
                    content: "question".into(),
                },
                PreparedMessage {
                    role: "assistant".into(),
                    content: "answer".into(),
                },
            ],
        }];
        let (samples, skipped, truncated) =
            tokenize_prepared_conversations(&conversations, &tokenizer, &template, 128).unwrap();
        assert_eq!(samples.len(), 1);
        assert_eq!(skipped, 0);
        assert_eq!(truncated, 0);
        assert!(samples[0].loss_mask.iter().skip(1).any(|target| *target));
        assert!(samples[0].loss_mask.iter().any(|target| !*target));
    }

    #[test]
    fn tokenization_left_truncation_retains_assistant_targets() {
        let tokenizer = tiny_training_tokenizer();
        let template = JinjaChatTemplate::new(PLAIN, "", "").unwrap();
        let long_question = vec!["question"; 180].join(" ");
        let conversations = vec![PreparedConversation {
            schema_version: 1,
            conversation_id: "truncated".into(),
            messages: vec![
                PreparedMessage {
                    role: "user".into(),
                    content: long_question,
                },
                PreparedMessage {
                    role: "assistant".into(),
                    content: "answer".into(),
                },
            ],
        }];
        let (samples, skipped, truncated) =
            tokenize_prepared_conversations(&conversations, &tokenizer, &template, 128).unwrap();
        assert_eq!(samples.len(), 1);
        assert_eq!(skipped, 0);
        assert_eq!(truncated, 1);
        assert_eq!(samples[0].ids.len(), 128);
        assert!(samples[0].loss_mask.iter().skip(1).any(|target| *target));
    }
    #[test]
    fn checksum_matches_fnv1a_reference() {
        assert_eq!(checksum(b"abc"), "e71fa2190541574b");
    }

    #[test]
    fn resource_profiles_are_explicitly_validated() {
        assert!(valid_profile("efficiency"));
        assert!(valid_profile("balanced"));
        assert!(valid_profile("performance"));
        assert!(!valid_profile("unknown"));
    }

    #[test]
    fn identifiers_reject_path_separators() {
        assert!(valid_id("dataset-123"));
        assert!(!valid_id("../dataset"));
        assert!(!valid_id(""));
    }
}

/// A Hugging Face model directory accepted as a future LoRA training input.
/// This inspection never imports, copies, opens for writing, or modifies model files.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingModelInspection {
    pub path: String,
    pub model_type: String,
    pub architectures: Vec<String>,
    pub tensor_file_count: usize,
    pub tensor_bytes: u64,
    pub tokenizer_bytes: u64,
    pub estimated_training_memory_bytes: u64,
    pub safe_memory_budget_bytes: u64,
    pub available_memory_bytes: u64,
    pub likely_to_fit: bool,
    pub supported: bool,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub fn inspect_training_model(
    path: String,
    profile: String,
) -> Result<TrainingModelInspection, String> {
    if !valid_profile(&profile) {
        return Err("Resource profile must be efficiency, balanced, or performance.".into());
    }
    let model_dir = Path::new(path.trim())
        .canonicalize()
        .map_err(|e| format!("Could not resolve Hugging Face model directory: {e}"))?;
    if !model_dir.is_dir() {
        return Err("Training model path must be a directory, not a GGUF file.".into());
    }

    let config_path = model_dir.join("config.json");
    let config_meta = fs::metadata(&config_path)
        .map_err(|_| "Training model directory is missing config.json.".to_owned())?;
    if !config_meta.is_file() || config_meta.len() > 2 * 1024 * 1024 {
        return Err("config.json must be a regular file no larger than 2 MiB.".into());
    }
    let config_bytes =
        fs::read(&config_path).map_err(|e| format!("Could not read config.json: {e}"))?;
    let config: serde_json::Value = serde_json::from_slice(&config_bytes)
        .map_err(|e| format!("config.json is invalid: {e}"))?;
    let model_type = config
        .get("model_type")
        .and_then(|v| v.as_str())
        .ok_or("config.json does not declare model_type.")?
        .to_ascii_lowercase();
    let architectures = config
        .get("architectures")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let supported = matches!(model_type.as_str(), "llama" | "qwen2")
        && architectures
            .iter()
            .any(|name| name.contains("ForCausalLM"));
    if !supported {
        return Err(format!(
            "Unsupported training architecture '{model_type}'. This trainer path currently accepts Llama or Qwen2 causal language models only."
        ));
    }

    for required in ["tokenizer.json", "tokenizer_config.json"] {
        let metadata = fs::metadata(model_dir.join(required))
            .map_err(|_| format!("Training model directory is missing {required}."))?;
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 64 * 1024 * 1024 {
            return Err(format!(
                "{required} must be a non-empty regular file no larger than 64 MiB."
            ));
        }
    }

    let mut tensor_file_count = 0usize;
    let mut tensor_bytes = 0u64;
    for entry in
        fs::read_dir(&model_dir).map_err(|e| format!("Could not list model directory: {e}"))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let file_type = entry.file_type().map_err(|e| e.to_string())?;
        if file_type.is_file()
            && entry.path().extension().and_then(|v| v.to_str()) == Some("safetensors")
        {
            let size = entry.metadata().map_err(|e| e.to_string())?.len();
            if size == 0 {
                return Err("A safetensors shard is empty.".into());
            }
            tensor_file_count += 1;
            tensor_bytes = tensor_bytes
                .checked_add(size)
                .ok_or("Combined safetensors size exceeds supported limits.")?;
        }
    }
    if tensor_file_count == 0 {
        return Err(
            "Training model directory contains no top-level .safetensors weight files.".into(),
        );
    }

    let tokenizer_bytes = ["tokenizer.json", "tokenizer_config.json"]
        .iter()
        .map(|name| {
            fs::metadata(model_dir.join(name))
                .map(|m| m.len())
                .unwrap_or(0)
        })
        .sum();
    // Harpia materializes base weights in FP32. This conservative multiplier
    // accounts for conversion plus activations/optimizer overhead; it is a gate,
    // not a promise of successful training.
    let estimated_training_memory_bytes = tensor_bytes
        .saturating_mul(3)
        .saturating_add(1536 * 1024 * 1024);
    let resource = crate::resource::inspect(&profile);
    let likely_to_fit = estimated_training_memory_bytes <= resource.safe_memory_budget_bytes
        && estimated_training_memory_bytes <= resource.available_memory_bytes;
    let mut warnings = vec![
        "This is model-directory validation only. It does not start training or modify model files.".to_owned(),
        "The current chat engine accepts GGUF; this training input must be a separate Hugging Face directory.".to_owned(),
        "The memory estimate is conservative but heuristic; successful allocation is not guaranteed.".to_owned(),
        "Only Llama and Qwen2 causal language model configurations are accepted by this planned training path.".to_owned(),
    ];
    if !likely_to_fit {
        warnings.push("The estimated CPU fine-tuning footprint exceeds the current safe budget or available memory. Do not start training with this model on the current resource profile.".to_owned());
    }
    Ok(TrainingModelInspection {
        path: model_dir.to_string_lossy().into_owned(),
        model_type,
        architectures,
        tensor_file_count,
        tensor_bytes,
        tokenizer_bytes,
        estimated_training_memory_bytes,
        safe_memory_budget_bytes: resource.safe_memory_budget_bytes,
        available_memory_bytes: resource.available_memory_bytes,
        likely_to_fit,
        supported,
        warnings,
    })
}
