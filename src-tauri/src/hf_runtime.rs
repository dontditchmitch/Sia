use harpia_core::traits::{GenerationParams, Tokenizer};
use harpia_core::types::Message;
use harpia_local::{DType, Device, TextGenerator};
use std::path::{Path, PathBuf};

/// Per-request context accounting returned after successful Hugging Face generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HfGenerationResult {
    pub text: String,
    pub prompt_tokens: usize,
    pub context_length: usize,
    pub trimmed_turns: usize,
}

/// CPU Hugging Face inference runtime with an optional PEFT LoRA adapter.
pub struct HfRuntime {
    generator: TextGenerator,
    base_model: PathBuf,
    adapter: Option<PathBuf>,
    context_length: usize,
}

impl HfRuntime {
    /// Load a local Llama/Qwen2 base model and optionally merge a PEFT LoRA adapter.
    /// Both directories are canonicalized before they are passed to Harpia.
    pub fn load(base_model: &Path, adapter: Option<&Path>) -> Result<Self, String> {
        let base_model = base_model
            .canonicalize()
            .map_err(|error| format!("Could not resolve Hugging Face base model: {error}"))?;
        if !base_model.is_dir() {
            return Err("Hugging Face base model must be a directory.".into());
        }

        let adapter = adapter
            .map(|path| {
                let canonical = path.canonicalize().map_err(|error| {
                    format!("Could not resolve PEFT adapter directory: {error}")
                })?;
                if !canonical.is_dir() {
                    return Err("PEFT adapter path must be a directory.".into());
                }
                for required in ["adapter_config.json", "adapter_model.safetensors"] {
                    let file = canonical.join(required);
                    let metadata = std::fs::metadata(&file)
                        .map_err(|error| format!("Adapter is missing {required}: {error}"))?;
                    if !metadata.is_file() || metadata.len() == 0 {
                        return Err(format!("Adapter file {required} is empty or invalid."));
                    }
                }
                Ok(canonical)
            })
            .transpose()?;

        let config_path = base_model.join("config.json");
        let config_text = std::fs::read_to_string(&config_path)
            .map_err(|error| format!("Could not read Hugging Face model config.json: {error}"))?;
        let config: serde_json::Value = serde_json::from_str(&config_text)
            .map_err(|error| format!("Hugging Face config.json is invalid: {error}"))?;
        let context_length = config
            .get("max_position_embeddings")
            .and_then(serde_json::Value::as_u64)
            .filter(|value| (128..=1_000_000).contains(value))
            .ok_or("Model config must declare max_position_embeddings between 128 and 1,000,000.")?
            as usize;

        let generator = TextGenerator::load_with_adapter(
            &base_model,
            adapter.as_deref(),
            &Device::Cpu,
            DType::F32,
        )
        .map_err(|error| format!("Could not load local Hugging Face model/adapter: {error}"))?;

        Ok(Self {
            generator,
            base_model,
            adapter,
            context_length,
        })
    }

    /// Generate a reply while keeping prompt + requested output inside the model context.
    /// Oldest complete user/assistant turns are removed first; system and current user
    /// messages are retained. The prompt is measured with the model's own tokenizer.
    pub fn generate(
        &self,
        messages: &[Message],
        max_new_tokens: u32,
    ) -> Result<HfGenerationResult, String> {
        if messages.is_empty() {
            return Err("At least one chat message is required.".into());
        }
        if !(1..=2048).contains(&max_new_tokens) {
            return Err("Generation length must be between 1 and 2,048 tokens.".into());
        }

        if messages.first().map(|message| &message.role) != Some(&harpia_core::types::Role::System)
            || messages.last().map(|message| &message.role) != Some(&harpia_core::types::Role::User)
        {
            return Err("Chat history must start with a system message and end with the current user message.".into());
        }
        let mut selected = messages.to_vec();
        let mut trimmed_turns = 0usize;
        let encoding = loop {
            let prompt = self
                .generator
                .render_chat(&selected)
                .map_err(|error| format!("Could not render the model chat template: {error}"))?;
            let encoding = self
                .generator
                .tokenizer()
                .encode(&prompt, false)
                .map_err(|error| format!("Could not tokenize the chat prompt: {error}"))?;
            if encoding.ids.len().saturating_add(max_new_tokens as usize) <= self.context_length {
                break encoding;
            }

            // Keep the system prompt and final current-user message; remove the
            // oldest saved user/assistant pair. If no complete pair remains,
            // the current request itself is too large for this model.
            if selected.len() <= 3 {
                return Err(format!(
                    "This message needs {} prompt tokens plus {} output tokens, exceeding the model's {}-token context window. Shorten the message or lower Max new tokens.",
                    encoding.ids.len(), max_new_tokens, self.context_length
                ));
            }
            if selected.get(1).map(|message| &message.role) != Some(&harpia_core::types::Role::User)
                || selected.get(2).map(|message| &message.role)
                    != Some(&harpia_core::types::Role::Assistant)
            {
                return Err("Saved chat history is not composed of complete user/assistant turns; reload the conversation before retrying.".into());
            }
            selected.drain(1..3);
            trimmed_turns += 1;
        };
        let params = GenerationParams {
            max_new_tokens,
            ..self.generator.default_params()
        };
        let text = self
            .generator
            .generate_with(&encoding.ids, &params, None, |_| {})
            .map(|result| result.text)
            .map_err(|error| format!("Local Hugging Face generation failed: {error}"))?;
        Ok(HfGenerationResult {
            text,
            prompt_tokens: encoding.ids.len(),
            context_length: self.context_length,
            trimmed_turns,
        })
    }

    pub fn context_length(&self) -> usize {
        self.context_length
    }

    pub fn base_model_path(&self) -> &Path {
        &self.base_model
    }

    pub fn adapter_path(&self) -> Option<&Path> {
        self.adapter.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harpia_core::types::Message;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_directory() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("sia-hf-runtime-{}-{stamp}", std::process::id()))
    }

    #[test]
    fn loads_and_generates_with_tiny_cpu_qwen2_fixture() {
        let root = temporary_directory();
        let model = root.join("model");
        std::fs::create_dir_all(&model).unwrap();
        harpia_local::testing::qwen2(&model).unwrap();

        let runtime = HfRuntime::load(&model, None).unwrap();
        assert_eq!(runtime.base_model_path(), model.canonicalize().unwrap());
        let reply = runtime.generate(
            &[
                Message::new(harpia_core::types::Role::System, "You are Sia."),
                Message::user("hello"),
            ],
            4,
        );
        assert!(reply.is_ok(), "CPU generation should complete: {reply:?}");

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_missing_adapter_artifacts_before_loading() {
        let root = temporary_directory();
        let model = root.join("model");
        let adapter = root.join("adapter");
        std::fs::create_dir_all(&model).unwrap();
        std::fs::create_dir_all(&adapter).unwrap();
        harpia_local::testing::qwen2(&model).unwrap();

        let result = HfRuntime::load(&model, Some(&adapter));
        assert!(result.is_err());
        assert!(result.err().unwrap().contains("adapter_config.json"));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_chat_and_out_of_range_generation_length() {
        let root = temporary_directory();
        let model = root.join("model");
        std::fs::create_dir_all(&model).unwrap();
        harpia_local::testing::qwen2(&model).unwrap();
        let runtime = HfRuntime::load(&model, None).unwrap();

        assert!(runtime.generate(&[], 4).is_err());
        assert!(runtime.generate(&[Message::user("hello")], 0).is_err());
        assert!(runtime.generate(&[Message::user("hello")], 2049).is_err());

        std::fs::remove_dir_all(root).unwrap();
    }
}
