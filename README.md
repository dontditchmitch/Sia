# Sia

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

## Current status — 0.9.0 development

Implemented foundations: Tauri 2/Rust desktop shell; on-demand OS/CPU/memory/storage inventory; Efficiency, Balanced, and Performance resource-planning profiles; advisory memory and CPU estimates; persistent local settings; OS-specific app-data folders; local GGUF v2/v3 import and metadata registry.

Implemented in 0.6.0: CPU-only GGUF inference integration through the pure-Rust `llama-rs` runtime; local model loading from Sia's managed model library; an in-memory chat session with model chat-template/tokenizer handling; message generation on a blocking worker so inference does not run on the UI thread; load/unload/status commands; and a chat interface.

Implemented in 0.6.1: persistent local conversation transcripts, history selection, startup transcript restoration, and backup recovery. In 0.6.2: optional restoration of recent conversation turns into the model's system context, bounded by actual tokenizer counts, a generation reserve, and a 40-turn cap. In 0.7.0: local JSON conversation import, validation preview, normalized JSONL preparation, and per-dataset manifests with source/prepared checksums. In 0.8.0: training configuration, verified dataset/model selection, resource preflight, checkpoint-directory writability checks, and saved preflight plans.

PR #4, which introduced persistent conversations, is merged into `main` (merge commit `f6f76c06dbb3b73c377dce76039b9ba4ce389ad6`). Saved transcript display and optional context restoration are separate: when enabled, the latest whole turns are included in a clearly marked reference transcript in the system prompt; the feature does not replay messages as native alternating chat-template turns.

Not yet complete: streaming token display, mid-generation cancellation, multiple simultaneous loaded models, GPU acceleration, model downloads, signed updater, and full packaged desktop runtime verification. CPU LoRA SFT runs through Harpia on a background worker with polled loss/progress, epoch-boundary cancellation, resumable checkpoints, and PEFT adapter export. Completed adapters can now be selected for CPU Hugging Face inference in Chat; real trained-adapter smoke tests and packaged desktop validation remain outstanding. 0.6.0 is merged into `main` (PR #3, merge commit `1b8993fb02f2f9af912c360a2eb1c4f7e18663ff`).

## Harpia CPU LoRA backend (0.9.0 development)

The 0.9.0 development branch pins `harpia-train 0.3.0`, `harpia-data 0.3.0`, and `harpia-local 0.3.0` for CPU LoRA supervised fine-tuning, assistant-mask/tokenization, and local Hugging Face inference. Harpia documents Llama and Qwen2 decoder SFT with PEFT adapter export. Its documented minimum Rust version is 1.94 because it uses Candle 0.11. The current Sia CI uses the latest stable Rust toolchain; a future pinned-toolchain policy must preserve this minimum.

Sia now passes prepared, model-tokenized assistant-masked samples to Harpia's train_lora_sft on a background worker. The Training workspace can start a resource-approved plan, poll live step/loss progress, request cancellation between epochs, resume from Harpia's epoch checkpoint, and inspect the run output directory. Tokenized samples remain in memory for the job; no persistent cache is created. Source inspection of Harpia 0.3.0's LoRA implementation shows that the training path passes the configured LoRA dropout into the decoder, saves optimizer state at epoch boundaries, and restores it when `resume` is enabled. The crate-level overview text conflicts with these implementation details, so Sia will rely on the pinned source behavior plus regression tests rather than the overview summary. Harpia's `stop_after` option is epoch-granular, not an immediate mid-batch cancellation mechanism. Harpia 0.3.0 does provide a separate adapter-capable inference API: `harpia_local::TextGenerator::load_with_adapter` merges a PEFT adapter into a Hugging Face Llama/Qwen2 model directory. The crate's package README metadata appears stale, but its published API docs and v0.3.0 source expose the implementation. Sia includes an `hf_runtime` module wrapping `TextGenerator::load_with_adapter` on CPU and model-native chat-template generation. It is integrated as a selectable Hugging Face + LoRA Chat backend alongside the existing `llama-rs` GGUF path, with saved conversations bound to their base model and adapter. Runtime context is measured with the model tokenizer and oldest complete saved turns are trimmed when needed.

## Model-aware tokenization preview (0.9.0 development)

The Training workspace now has a tokenization-preview action. It re-verifies the selected prepared dataset, loads `tokenizer.json` and the model's `chat_template` from `tokenizer_config.json`, renders each conversation with Harpia's Jinja template implementation, and derives per-token assistant-only loss masks from rendered assistant byte spans. It does not use a generic fallback template or add another BOS/EOS layer on top of the template output. Long samples are explicitly left-truncated to the selected sequence length so the latest context/answer is retained. The preview reports token/sample counts, skipped samples, truncations, and warnings. Safety caps are 50,000 samples and 8 million retained tokens.

The preview action remains available independently. Starting a saved plan revalidates the dataset and HF model, rebuilds tokenized samples, and invokes the Harpia optimizer. A real Hugging Face model smoke test and CI verification are still pending.

## Prepared training-data validation (0.9.0 development)

The training preflight now re-parses the prepared JSONL after verifying the manifest's source/prepared checksums and byte lengths. It enforces schema version 1, UTF-8 JSONL records, conversation IDs, user/assistant-only roles, non-empty message text, per-message size limits, dataset size/line/count caps, and agreement between parsed conversation/message counts and manifest counts. Unit tests cover multiple records/turns, missing assistant targets, unsupported roles, empty assistant text, malformed JSON, and empty datasets. This is validation only: no tokenizer, chat-template renderer, optimizer, or model update is invoked.

## Training pipeline status (0.9.0 development)

The prepared JSONL format contains schemaVersion, conversationId, and ordered user/assistant messages. Sia renders each conversation with the selected model's Jinja chat template, tokenizes with that model's tokenizer, and creates assistant-only loss masks. The exact model-provided template is required; Sia does not silently substitute ChatML or Llama 3 defaults.

CI run 49825426930 exposed formatting differences, which were corrected. The earlier parser/tokenizer CI runs exposed and corrected formatting and JSONL fixture issues. The CPU LoRA execution commits have not yet produced a new GitHub Actions run. The CI workflow now also listens for pushes to `0.9.0-cpu-lora-training`, in addition to PR updates, to make branch validation explicit. If no run appears, repository Actions settings or workflow permissions need investigation.

## Training model compatibility inspection (0.9.0 development)

Open **Training** and inspect a separate Hugging Face model directory. It must contain a supported Llama or Qwen2 causal-LM configuration in `config.json`, `tokenizer.json`, `tokenizer_config.json`, and one or more non-empty `.safetensors` shards. This path is intentionally separate from the GGUF model library used for chat inference. Inspection is read-only: Sia does not copy or modify the selected base model.

The inspection estimates CPU fine-tuning memory from aggregate weight-file size and compares it with both the active profile budget and currently available memory. It is a conservative heuristic, not a guarantee. A model that fits inference may still be unsuitable for fine-tuning, especially on 4 GB systems. The training command now uses this inspection as a preflight gate before loading weights and starting LoRA SFT. Memory estimates remain heuristic.

## Dataset preparation (0.7.0)

Open **Datasets**, enter the full path to a JSON conversation export, and select **Preview & validate** before preparing it. Sia accepts a conversation object with a messages array, an object containing a conversations array, or an array of conversation objects. Messages may use role plus string content/text, text-part arrays, or an object containing text. User and assistant messages are retained in order; system, developer, tool, empty, and other non-training messages are skipped with warnings. Each prepared conversation needs both user and assistant messages. Duplicate IDs, malformed structures, unsupported content, and messages over 64 KiB are rejected. Source files are limited to 64 MiB.

The source JSON is copied unchanged into app-data datasets/imports; prepared records are written separately as JSONL under datasets/prepared, with manifests under datasets/manifests. Manifests include schema, counts, normalization rules, source/prepared sizes and FNV-1a 64-bit checksums. The library rechecks both artifact hashes and sizes and warns if data is missing or changed. These checksums are not cryptographic signatures. Preparation does not train a model, alter weights, or create checkpoints.

## Training preflight (0.8.0)

Open **Training**, select a verified prepared dataset and registered Hugging Face Llama/Qwen2 base model, and configure epochs, gradient accumulation, sequence length, and learning rate. Sia revalidates dataset checksums, model files, tokenizer/template metadata, and the resource budget. A plan exceeding the estimate is saved as blocked. Start the plan to launch CPU LoRA SFT on a background worker. The UI polls progress/loss and allows cancellation between epoch checkpoints.

A saved plan records the selected inputs, configuration, estimates, preflight checklist, and intended checkpoint directory/policy. Sia performs a temporary write/flush probe in the checkpoint directory and removes the probe. It does not create a checkpoint. Plans are stored under app-data `training/plans` using a temporary file, flush, and atomic rename. **No training starts, no progress is simulated, and model weights remain unchanged.** The UI reports 0% because execution has not begun.

## Model library (0.5.0)

Open **Models** and enter the full path to a local `.gguf` file. Sia accepts GGUF version 2 and 3 files, validates the magic header, supported version, bounded header/metadata fields, and required model architecture metadata, then copies the model into the operating-system application-data directory. The original source file is left unchanged.

The registry records the display name, architecture, file type and parameter count when available, file size, local copy path, and import timestamp. This is bounded header/metadata validation—not a complete integrity check of tensor descriptors or tensor payloads. GGUF v1 and non-GGUF formats are not supported by the importer.

## Local chat and inference (0.6.2 development)

1. Import a compatible GGUF model from **Models**.
2. Open **Chat**, select the imported model, and choose **Load model**.
3. Wait for the local model to load, then send a message.
4. Choose **Unload** when finished to release model resources.

The runtime is configured CPU-only; no GPU backend is compiled or selected. Model loading and generation run in background blocking workers. Conversation transcripts are stored locally and survive restarts. The runtime's token context is session-only. When loading a conversation, **Restore recent context** is enabled by default; Sia measures the formatted prompt with the model tokenizer, restores only the newest complete turns that fit, reserves 128 tokens for the next user message and the configured 128-token response, and considers at most 40 turns. The UI reports restored and omitted turns. Disable the option for a fresh context. Replies are currently returned as complete messages rather than streamed token-by-token. The context is capped at 1,024 tokens and generation at 128 tokens per turn in this initial integration. These are conservative initial limits, not configurable settings yet.

A successful import does not guarantee that every GGUF architecture or model variant is supported by the inference runtime. The importer accepts GGUF v2/v3 headers, while actual loadability depends on the runtime's architecture and tensor support. Model compatibility should be tested on the target model before relying on it.

### Low-memory guidance

A 4 GB computer should use a very small quantized model and close other memory-heavy applications before loading it. A model's file size is not its complete runtime memory requirement: context/KV cache, temporary activations, operating system use, and other applications add overhead. Sia's existing workload estimator is advisory and is not yet connected to a hard pre-load memory gate. Loading an oversized model can fail or cause system memory pressure.

## Technology

- Tauri 2, Rust, HTML/CSS/JavaScript
- `sysinfo 0.33.1` for cross-platform system inventory and memory readings
- `llama-rs 0.24.0` with default features disabled and CPU feature enabled for GGUF inference
- serde and serde_json for Tauri command serialization and local metadata

The selected runtime is a pure-Rust CPU inference implementation, avoiding a required C/C++/CMake llama.cpp build toolchain. GPU features are deliberately not enabled in this milestone. The runtime's API and supported model architectures may change between crate releases; Sia pins the dependency to 0.24.0 pending a deliberate compatibility review.

## Prerequisites

Install stable Rust, Node.js 22 or newer, npm, and the platform-specific Tauri prerequisites described in the official [Tauri prerequisites guide](https://tauri.app/start/prerequisites/).

On Windows, install the Microsoft C++ Build Tools and WebView2 runtime as required by Tauri. On Ubuntu/Linux, install the WebKitGTK and GTK development packages required by Tauri. The CI workflow installs its Linux packages explicitly; other distributions may use different package names.

## Run

Run these commands from the repository root on Windows PowerShell, Linux, or macOS:

```sh
npm install
npm run dev
```

The dev script generates platform icons from the maintained SVG source before starting Tauri.

## Build

```sh
npm install
npm run build
```

To regenerate icons independently, run `npm run icons`. Generated platform icon files are build artifacts; `src-tauri/icons/sia.svg` is the maintained source. A direct `cargo build` bypasses the icon-generation script and may fail if generated icon files are absent.

## Local storage and settings

Sia stores settings and user data beneath the OS-specific Tauri application-data directory, not beside the executable. Settings use a versioned JSON schema and are saved when the resource profile changes. Before replacing settings, Sia preserves a `settings.json.bak` copy. If settings are invalid, Sia attempts backup recovery; otherwise it uses safe defaults while preserving the original file and displaying a warning.

Storage folders are initialized for settings, models, datasets, training, conversations, checkpoints, logs, and backups. Saved preflight plans are stored under `training/plans`; this is separate from the `checkpoints` directory. Imported GGUF model files are copied into the local models folder; model metadata is stored in `models/registry.json` using schema version 1. Conversation transcripts are stored as version-1 JSON documents in the conversations folder. Replaced files retain one `.json.bak` recovery copy. Model token context is separate, in memory only, and is not restored from those documents. Cloud synchronization and destructive cleanup are not implemented. Back up the app-data directory to preserve settings and imported models.

## Resource manager

Open **Settings** to choose a resource profile and refresh current system memory information. Efficiency, Balanced, and Performance adjust planning targets and suggested CPU thread counts; they do not impose operating-system limits. The workload estimator accepts a model file size and provides rough inference or training memory estimates against a conservative budget. The Training workspace now maintains a separate Hugging Face model registry under app-data training/models.json. Register a local Llama/Qwen2 model directory, then select it alongside a verified prepared dataset to create a saved preflight plan. Registration stores the canonical directory path and weight-file size; it does not copy or modify the model. Moving or deleting the source directory invalidates the registration. GGUF chat models remain in the separate inference library. Preflight revalidates the HF model files, resource budget, and checkpoint-directory writability. Starting a plan invokes the Harpia CPU LoRA trainer and writes checkpoints/PEFT artifacts under training/runs/<plan-id>.

Resource estimates are advisory approximations. They do not guarantee that a model fits. Actual usage depends on model architecture, quantization, context length, batch size, runtime, and other applications. GPU capability remains unknown because GPU inspection is not implemented.

## Validation status

Sia 0.9.0 CPU LoRA execution is implemented on this branch. GitHub Actions run **51176520044** passed frontend syntax, Windows and Ubuntu Rust formatting, unit tests, and Cargo checks. A separate CPU Hugging Face inference runtime helper has now been added using the pinned Harpia 0.3.0 `harpia-local` crate; it supports loading a local Llama/Qwen2 base directory with an optional PEFT adapter and generating from model-native chat messages. It is not yet connected to the Chat UI or conversation persistence. Tiny CPU Qwen2 runtime tests are included but await CI on the latest commits. No real-model training, adapter merge, packaged desktop build, or interactive end-to-end run is claimed.


The 0.5.0 PR was merged into `main` with merge commit `5ea23ad0ad0162421e17a0e38420dae094ee43e0`. GitHub Actions run **49626947141** passed on Windows and Ubuntu, including icon generation, Rust formatting, Rust tests, Cargo check, and frontend syntax. This does not cover packaged installer creation or interactive desktop inference.

The 0.7.0 dataset-preparation checks passed GitHub Actions run **49654084133** on Windows and Ubuntu: frontend syntax, Rust formatting, unit tests, and Cargo check. The later documentation-only CI run is tracked separately.

The 0.6.1 PR CI run (**49639853830**) passed frontend syntax, Windows and Ubuntu Rust formatting, unit tests, and Cargo check. An initial formatting-only failure (**49636972765**) was corrected before the passing run.

The initial 0.6.0 CI run (**49629109456**) exposed a formatting issue. It was corrected before merge. Final PR CI run **49630637631** passed frontend syntax and Windows/Ubuntu Rust formatting, unit tests, and Cargo check. No local Rust formatter, test, or build result is claimed. An actual model-load/chat smoke test against a real compatible GGUF model remains outstanding and is not part of the current CI workflow.

## Documentation
- [0.9.0 CPU LoRA execution update dump](docs/update-dumps/v0.9.0-cpu-lora-execution.md)
- [0.8.0 training preflight update dump](docs/update-dumps/v0.8.0-training-preflight.md)
- [0.7.0 dataset preparation update dump](docs/update-dumps/v0.7.0-dataset-preparation.md)
- [0.6.2 context restoration update dump](docs/update-dumps/v0.6.2-context-restoration.md)

- [Architecture and Feature Guide](docs/architecture-and-feature-guide.md)
- [Changelog](docs/CHANGELOG.md)
- [0.2.0 hardware detection update dump](docs/update-dumps/v0.2.0-hardware-detection.md)
- [0.3.0 adaptive resource management update dump](docs/update-dumps/v0.3.0-adaptive-resource-management.md)
- [0.4.0 local storage and settings update dump](docs/update-dumps/v0.4.0-local-storage-and-settings.md)
- [0.5.0 initial model engine update dump](docs/update-dumps/v0.5.0-initial-model-engine.md)
- [0.6.0 local inference and chat update dump](docs/update-dumps/v0.6.0-local-inference-chat.md)
- [0.6.1 persistent conversations update dump](docs/update-dumps/v0.6.1-persistent-conversations.md)

No license has been selected yet. Public visibility does not itself grant reuse rights.


## Chat backends: GGUF and trained Hugging Face adapters

Chat now supports two local CPU inference paths:
- **GGUF:** the existing imported GGUF model library and llama-rs chat engine.
- **Hugging Face + LoRA:** a registered local Llama/Qwen2 safetensors base model paired with a completed Sia LoRA training run. Sia loads the PEFT adapter through Harpia's CPU runtime.

Completed adapters appear in the Chat **Trained adapter** selector. Choosing one creates a conversation bound to its base-model ID and adapter ID. The saved conversation retains that backend identity; switching to a different conversation unloads the active model to avoid mixing contexts. The context-restoration toggle controls whether recent saved turns are supplied to Hugging Face generation. GGUF conversations retain their existing restoration path.

This integration is newly implemented. The latest CI passed frontend syntax and Ubuntu checks, but a Windows-only adapter-path test failure was found and fixed; the fix is awaiting rerun. Tiny Qwen2 fixture tests exercise runtime plumbing only; no real trained adapter has yet been validated end-to-end. CPU memory use can be substantial, particularly because the current Harpia inference path loads FP32 weights. Before loading, Sia now estimates base-model expansion, adapter weights, and runtime overhead against both the selected resource profile's safe budget and currently available memory; it repeats the check immediately before model initialization. This is a conservative heuristic, not a guarantee of allocation success. GGUF remains available as before.

### Hugging Face Chat generation controls (0.9.0 development)

For Hugging Face + LoRA conversations, Chat exposes a **Max new tokens** setting from 16 to 2,048 (default 256). The value is validated in the frontend and Rust command before generation. The existing **Restore recent context** toggle controls whether saved conversation turns are included; when disabled, only the system prompt and current message are sent. These controls currently apply to Hugging Face generation; the GGUF backend continues using its runtime defaults. The token limit bounds generated output, not the input context, and does not guarantee that a prompt fits the model's context window.


### Hugging Face context management
Hugging Face + LoRA chat reads `max_position_embeddings` from the imported model's `config.json`. Before generation, Sia tokenizes the rendered chat prompt with that model's tokenizer and removes the oldest complete saved user/assistant turns until the prompt plus requested output fits the detected context window. The system prompt and current message are retained. If those alone exceed the window, generation is rejected with a size diagnostic. This is token-aware prompt fitting; it does not enlarge the model's architectural context window. GGUF context handling remains controlled by its existing runtime.


## Live Hugging Face context feedback (0.9.0 development)

Each successful Hugging Face + LoRA chat request now returns the rendered prompt token count, the model's detected context-window length, and the number of oldest saved turns removed to fit the request. Chat displays this usage after generation and explicitly reports automatic history trimming. GGUF requests retain their existing response text behavior inside the new structured command result. Context accounting describes prompt tokens before generation; it is not a measure of generated-token usage. Real trained-adapter validation remains outstanding.
