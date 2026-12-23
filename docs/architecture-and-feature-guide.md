# Sia — Architecture and Feature Guide

**Status:** Living document | **Last updated:** 2026-12-23

This guide distinguishes implemented behavior from planned features. Update it whenever implementation changes.

## Purpose and principles

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models. It should adapt to the host computer, keep workflows beginner-friendly, and never imply an unimplemented capability is available.

## Current architecture

- **Tauri 2:** native desktop window and IPC bridge.
- **Rust:** host inspection, resource estimates, settings persistence, GGUF model-library services, CPU inference, dataset preparation, and training preflight.
- **Frontend:** static HTML, CSS, and JavaScript.
- **System inventory:** `src-tauri/src/system.rs`.
- **Resource planning:** `src-tauri/src/resource.rs`.
- **Local settings/storage:** `src-tauri/src/storage.rs`.
- **GGUF import/registry:** `src-tauri/src/model.rs`.
- **Inference state and commands:** `src-tauri/src/inference.rs`.
- **Conversation documents and storage:** `src-tauri/src/conversations.rs`.
- **Dataset import, validation, and preparation:** `src-tauri/src/datasets.rs`.
- **Training-model inspection, CPU LoRA job lifecycle, configuration, and preflight plans:** `src-tauri/src/training.rs`.
- **Entry point/command registration:** `src-tauri/src/main.rs`.
- **Continuous checks:** `.github/workflows/ci.yml`.

## Current navigation and implemented scope

- **Chat:** choose an imported model, load/unload it, submit messages, and display complete responses from local CPU inference. Versioned transcripts persist locally; runtime token context remains session-only.
- **Datasets:** local JSON conversation preview, validation, normalization, JSONL preparation, manifests, and dataset listing.
- **Training:** inspect/register separate Hugging Face Llama/Qwen2 causal-LM directories; verify prepared JSONL and model tokenizer/chat template; preview assistant-only token masks; create resource-gated plans; run CPU LoRA SFT on a background thread; poll progress/loss; cancel between epochs; resume epoch checkpoints; export PEFT adapter artifacts. Chat can select completed PEFT adapters through the separate Hugging Face CPU runtime; the existing GGUF engine remains independently supported.
- **Models:** local GGUF v2/v3 import, bounded header/metadata validation, and registry listing.
- **Settings:** resource profile selection, point-in-time resource status, workload preflight estimates, persisted preferences, and local storage directory overview.

## Candidate LoRA training pipeline (0.9.0 development)

### Prepared data contract

The existing dataset preparer writes one JSON object per line. Each object contains `schemaVersion: 1`, `conversationId`, and `messages`, an ordered array of `{ role, content }` objects. Only non-empty user and assistant messages survive normalization; other roles and empty messages are skipped with warnings. Each retained conversation must contain at least one user and one assistant message. The source and prepared JSONL are checksum-verified by the dataset manifest before training preflight.

### Prepared JSONL integrity and shape validation

Before a training plan is created, Sia checks source/prepared artifact metadata against manifest byte lengths and hard 64 MiB/128 MiB caps before reading either file into memory. It then verifies both checksums and parses the prepared JSONL. The parser enforces schema version 1, UTF-8 records, bounded dataset/line/message sizes, valid conversation IDs, non-empty user/assistant messages, and at least one message from each role per conversation. It also compares parsed conversation and message totals with the manifest. This prevents a checksum-valid but structurally malformed prepared file from entering the future tokenizer stage. It does not yet tokenize text or create assistant loss masks.

### Model-aware tokenization and assistant loss masks

The Training workspace exposes a tokenization preview command. It re-verifies the selected prepared dataset, loads `HfTokenizer` from the model's `tokenizer.json`, and loads `JinjaChatTemplate` from that same model's `tokenizer_config.json`. Missing or invalid `chat_template` metadata is an error; Sia does not silently substitute a generic template. Harpia renders the conversation with assistant byte spans. The tokenizer returns byte offsets for tokens, and Harpia's `loss_mask` marks tokens overlapping assistant spans. The template is responsible for special tokens, so Sia calls encode without adding another tokenizer-level special-token layer.

Sequences longer than the configured limit are left-truncated at token boundaries to retain the latest context and assistant response. Samples without trainable assistant tokens are skipped; a dataset with no remaining target tokens is rejected. The preview reports total tokens, assistant target tokens, skipped samples and truncations. To protect memory on low-resource devices, tokenization is capped at 50,000 samples and 8 million retained tokens. The command reuses the exact verified in-memory conversation snapshot returned by dataset integrity validation, avoiding a second file read and a time-of-check/time-of-use gap. It currently discards the in-memory tokenized samples after producing its report; it does not yet persist a cache or start training.

### Harpia interface research

The selected candidate is Harpia 0.3.0. Its public API documents `JinjaChatTemplate` rendering with assistant byte spans, a token-level loss-mask helper, and `pack::TokenizedSample` containing token IDs and a per-token loss mask. `train_lora_sft` accepts a base model directory, output directory, `LoraTrainConfig`, tokenized samples, and a callback receiving step, total steps, and loss. This API is now partially integrated into Sia's tokenization-preview command; the optimizer invocation and training lifecycle are not wired yet.

The tokenizer and chat template must come from the selected model directory. Sia must not assume a generic ChatML or Llama 3 template if the model's own template is missing, malformed, or unsupported. Template rendering must preserve assistant-only loss spans, validate non-empty target masks, and make truncation explicit. Tokenizer/template API signatures still need direct source-level confirmation and compile-time tests before integration.

### Checkpoint and inference boundary

Source inspection of Harpia 0.3.0's `lora.rs` shows `Run::end_epoch` passing the optimizer to checkpoint save and `Run::resume` restoring it through checkpoint load; the training decoder also receives the configured LoRA dropout and is placed in training mode. This conflicts with the crate-level overview text, which appears stale. Sia must verify the behavior with dependency-level regression tests and a real interrupted/resumed run before making it a user-facing guarantee. Harpia's `stop_after` stops at an epoch boundary, not immediately in the middle of a batch. Harpia 0.3.0 exposes `harpia_local::TextGenerator::load_with_adapter`, which merges a PEFT adapter into a Hugging Face Llama/Qwen2 model directory. The `harpia-local` package README metadata appears stale, but its published rustdoc API and v0.3.0 source contain the implementation. Sia has integrated this runtime as a selectable Chat backend alongside the separate `llama-rs` GGUF path; the GGUF engine itself does not load PEFT adapters.

### CI status for this branch

Run `49825426930` passed frontend syntax but both Windows and Ubuntu jobs failed at `cargo fmt --check`; that formatting was corrected. Run `49826591335` then failed before formatting because the JSONL parser's newline byte literals were over-escaped; they were corrected and CRLF coverage was added. CI runs 49827254313 and 49827295930 failed at rustfmt line wrapping in `training.rs`; those exact changes are now committed as `a8ac7d752f8e8a6e888401a794565c65ac02a3b5`. Fresh CI must confirm formatting and run parser tests/Cargo checks.

## Hugging Face CPU inference memory preflight (0.9.0)

Before loading a registered Hugging Face base model with a completed LoRA adapter, `load_hf_model` validates the selected resource profile and estimates memory as twice the on-disk base tensor bytes, twice the adapter safetensors bytes, plus 1.5 GiB for tokenizer, context, activations, and runtime overhead. The factor-of-two weight allowance is intended to cover common FP16/BF16 source tensors materialized as FP32 by the current Harpia runtime. Sia compares the estimate against both the profile's safe memory budget and currently available memory. It repeats the resource check inside the background loading worker immediately before Harpia initialization. If either limit is exceeded, loading is blocked with a message showing the estimate and both limits.

This is a conservative admission heuristic, not an operating-system memory reservation or a guarantee that allocation will succeed. Actual requirements vary by architecture, tensor dtype, adapter rank, tokenizer, context length, allocator behavior, and other processes. The check applies to the Hugging Face + LoRA path; the existing GGUF load path is unchanged.

## System detection (0.2.0)

The user requests a scan; frontend invokes `inspect_system`; Rust uses `sysinfo` and serializes the snapshot. Inventory includes OS/kernel, CPU identifiers and core counts, runtime CPU features, memory, and disk volumes. GPU enumeration is not implemented; unknown GPU state must not be presented as hardware absence.

## Adaptive resource planning (0.3.0)

### Profiles

The frontend offers:
- **Efficiency:** 60% installed-memory planning target; 50% CPU planning target.
- **Balanced:** 70% memory; 75% CPU.
- **Performance:** 80% memory; 100% CPU.

The profile's memory budget is the lower of its installed-memory fraction and 75% of currently available memory. Suggested CPU threads are derived from the logical processor count and profile fraction, with at least one thread. These are planning targets only; they are not enforced by the operating system.

### Recommendation

A simple hardware heuristic recommends Efficiency below 8 GiB RAM or at two or fewer logical processors; Performance at 24 GiB or more and at least eight logical processors; otherwise Balanced. This is a starting recommendation, not a benchmark or proof of workload suitability.

### Workload preflight estimator

The user enters model file size in GB and chooses inference or training. Current coarse assumptions:
- Inference: 1.35 × model file size + 0.5 GiB.
- Training/fine-tuning: 4.5 × model file size + 1 GiB.

The estimate is advisory and is not yet wired into a hard pre-load model gate. It cannot precisely account for architecture, quantization, context/KV cache, activations, or other applications. A result marked within budget is not a guarantee.

### Resource refresh behavior

Resource status is refreshed on user request and when the profile changes. There is no background polling, dynamic adjustment, OS-level throttling, or automatic pause. The selected profile is persisted locally.

## Local storage and settings (0.4.0)

Tauri resolves the platform-specific application-data directory through its path API. `storage.rs` initializes separate `settings`, `models`, `datasets`, `training`, `conversations`, `checkpoints`, `logs`, and `backups` directories. Saved preflight plans are stored separately under `training/plans`; checkpoint artifacts, when implemented, will use `checkpoints`. The settings document is JSON with schema version 1 and a validated resource-profile value. The selected profile loads on startup and is saved when changed.

Settings writes use a temporary file, flush it, preserve the previous settings as `settings.json.bak`, and then replace the active file. Invalid settings trigger a backup-recovery attempt; if that fails, safe defaults are returned with a warning and the original file is left untouched. No file deletion, cleanup, cloud sync, or general schema migration framework is implemented.

Tauri commands: `get_app_settings`, `save_app_settings(settings)`, and `inspect_storage`.

## GGUF model library (0.5.0)

### Supported import format and parser boundary

The importer accepts local files with the `.gguf` extension and GGUF versions 2 and 3. It validates the magic header, supported version, a non-zero tensor count within a safety limit, bounded metadata counts/strings/arrays, supported metadata types, a maximum recursive array depth of 32, and non-empty `general.architecture`.

It reads `general.name`, `general.architecture`, `general.file_type`, and `general.parameter_count` when available and encoded in supported value types. Malformed/truncated metadata, unsupported versions, invalid UTF-8, excessive arrays/nesting, and unexpected types are rejected.

**Integrity boundary:** the importer parses only the GGUF header and metadata section. It does not verify tensor descriptors, tensor offsets, tensor payloads, or complete-file integrity. Successful import does not guarantee runtime compatibility.

### Import and registry flow

The user supplies a full path to a local GGUF file in Models. The backend canonicalizes the source path, checks that it is a regular file with a GGUF extension, validates header/metadata, then copies the source into app-data models. The original is unchanged. Registry: `models/registry.json`, schema version 1.

Each record includes generated ID, display name, architecture, optional file type and parameter count, file size, copied path, and import timestamp. Metadata is rendered as text, not HTML. Model contents are not uploaded or executed during import.

Tauri commands:
- `list_models`
- `import_model(source_path, display_name)`

Registry writes are intended for the single-user desktop flow and are not serialized against concurrent imports. Registry recovery is not exposed as a user workflow.

## Local inference and chat (0.6.0–0.6.2)

### Runtime selection

The initial inference backend uses `llama-rs 0.24.0` with Cargo default features disabled and only its `cpu` feature enabled. This avoids compiling the C/C++ llama.cpp source and its bindgen/CMake toolchain as part of Sia's default build. The dependency is pinned exactly to 0.24.0 while compatibility and build behavior are evaluated. GPU feature flags are not enabled.

The runtime provides GGUF loading, tokenizer access, architecture-specific model implementations, and a high-level chat engine. Sia delegates tokenizer and chat-template processing to the runtime rather than maintaining a second prompt-formatting implementation.

### Model loading and safety

The user selects a model ID already present in Sia's local registry. The backend resolves the corresponding path and canonicalizes it, then requires the resolved file to remain inside the managed app-data `models` directory. Arbitrary paths are not accepted by the inference command. Loading uses a blocking worker and creates an in-memory `ChatEngine` with a system prompt. Initial limits are 1,024 context tokens and 128 generated tokens per turn. The backend is CPU-only.

### Chat generation and state

The user message is validated (non-empty, at most 16 KiB) and passed to the loaded `ChatEngine` on a blocking worker. A mutex serializes access to the active chat engine. The engine maintains token context for the active app session; it is lost when Sia exits or the model is unloaded. In 0.6.1, transcripts are persisted separately as version-1 JSON documents under app-data `conversations/`, with model identity and ordered user/assistant turns. Selecting a saved transcript displays its history and unloads any active model to avoid mixing sessions. In 0.6.2, loading a saved conversation can optionally restore recent context. Sia selects up to 40 newest complete user/assistant pairs and measures the formatted first-turn prompt using the model's tokenizer. It includes the newest whole pairs that fit while reserving the configured generation length and 128 tokens for a next user message. The resulting transcript is embedded in a clearly marked reference section of the system prompt; it is not replayed as native alternating role messages. The UI reports restored/omitted turn counts and supports disabling restoration. The 128-token input reserve is not a hard message-size limit; a very long next message may still trigger the runtime's own trimming. The frontend displays complete responses; streaming token display and cancellation are not implemented.

Tauri commands:
- `load_model(model_id, conversation_id, restore_context)` — validates model/conversation ownership and optionally restores bounded recent context.
- `send_message(conversation_id, message)`
- `unload_model()`
- `get_model_status()`
- `create_conversation(model_id, model_name)`, `list_conversations()`, and `get_conversation(conversation_id)`

### Compatibility and low-memory limitations

GGUF import support and runtime architecture support are separate. The importer may accept a file whose architecture or tensor layout the runtime cannot load. Model loading can fail for unsupported models, malformed tensor sections, or insufficient memory. File size alone is not the complete memory requirement: weights, context/KV cache, temporary activations, and other processes contribute. On 4 GB systems, users should choose very small quantized models and close other applications. The resource estimator is advisory and is not yet used as a pre-load safety gate.

### Not yet implemented

- Training/fine-tuning execution, optimizer and gradient calculation, model-weight updates, live training progress, and cancellation.
- Checkpoint serialization, recovery/resume, retention enforcement, and restore UI.
- GPU inference and hardware/backend detection.
- Streaming tokens in the UI, stop/cancel controls, configurable context/token limits.
- Conversation deletion, rename, export/import, and native alternating-role replay of saved turns into the runtime context.
- Multiple simultaneously loaded models or concurrent chat sessions.
- Runtime model compatibility preflight against every tensor/architecture.
- Model downloads, deletion, provenance verification, or runtime binary updater.

Chat must not silently train or alter model weights.

## Dataset import and preparation (0.7.0)

The Datasets view accepts local JSON exports as a conversation object with messages, an object with a conversations array, or an array of conversation objects. Each message must expose a role and text content (string, text-part array, or object with text/parts). User and assistant messages are retained in original order. Other roles and empty messages are skipped with warnings; conversations lacking either training role are excluded. Duplicate IDs, invalid JSON/shape, unsupported message content, and messages above 64 KiB are rejected. Input is bounded to 64 MiB, 100,000 conversations, and 1,000,000 messages per conversation.

Preview reads and validates without writing. Preparation is a separate explicit action. The unchanged source is copied to app-data datasets/imports, normalized records are emitted as one JSONL conversation per line under datasets/prepared, and a schema-version-1 manifest is written under datasets/manifests. The manifest includes source/prepared file names, sizes, FNV-1a 64-bit checksums, counts, accepted roles, ordering rules, and warnings. Dataset listing rechecks both artifact sizes and checksums and surfaces integrity warnings; manifest paths are constrained to generated filenames. FNV-1a is not cryptographic. Artifacts use temporary-file publication and the manifest is published last.

Dataset preparation does not start training or change model weights. The 0.8.0 Training workspace consumes only manifest-verified prepared datasets.

## Candidate CPU LoRA backend (0.9.0 development)

The development branch pins `harpia-train = 0.3.0` and `harpia-data = 0.3.0` with the `tokenizers` feature enabled to expose `harpia_data::tokenize`. The backend's documented `train_lora_sft` interface consumes a Hugging Face base-model directory, output directory, `LoraTrainConfig`, and a slice of tokenized samples. Samples carry token IDs and a per-token loss mask; the intended dataset bridge must render the model's own chat template and mark assistant spans only. The backend documents Llama and Qwen2 causal decoders and PEFT-compatible adapter export.

**Compatibility constraints:** Harpia 0.3.0 requires Rust 1.94 through Candle 0.11. Its docs state that LoRA dropout is not applied. The crate overview says optimizer moments are not checkpointed, but the checkpoint module describes optimizer-state persistence; this documentation conflict must be resolved against source before Sia makes resume guarantees. The backend can optionally write merged weights, but Sia's current inference engine is GGUF-only; exported PEFT adapters are not automatically usable by that engine. The backend is CPU-capable, but this does not establish that a given model fits the user's memory budget.

**Current implementation state:** Sia now tokenizes verified prepared datasets with the selected model's tokenizer/chat template, builds assistant-only loss masks, and calls Harpia's CPU LoRA SFT function from a background worker. The UI polls job progress/loss and requests cooperative cancellation between epoch checkpoints. Harpia writes resumable checkpoints and PEFT adapter artifacts. A real-model smoke test and CI verification of this integration remain outstanding.

## Training configuration and preflight (0.8.0)

The Training workspace creates a saved preflight plan and can launch CPU LoRA SFT when the resource gate passes. The user selects a verified prepared dataset and registered Hugging Face model and supplies epochs (1–10), gradient accumulation (1–8), sequence length (power of two, 128–2048), and learning rate (0.000001–0.01). Checkpointing is currently fixed to Harpia's epoch boundaries; the former step interval field is not an active control.

Before a plan is saved, `training.rs`:
1. Validates the configuration and resource profile.
2. Reads the selected dataset manifest and verifies the unchanged source and prepared JSONL artifact against their recorded sizes and FNV-1a checksums.
3. Reads the separate Hugging Face training-model registry, confirms the model ID exists, canonicalizes the source directory, re-inspects the Llama/Qwen2 config/tokenizer/safetensors files, and checks aggregate weight size against the registry.
4. Refreshes the current profile's available-memory budget and estimates training memory from model file size, batch size, and sequence length. This is a heuristic, not a guarantee. A plan over budget is saved with a blocked status.
5. Creates the checkpoints directory if needed, writes and flushes a short temporary probe, then removes it to confirm directory writability without creating a checkpoint.

Plans are JSON schema version 1 under app-data `training/plans`. Writes use a unique temporary file, flush/sync, and rename. Each plan records selected inputs, configuration, estimated memory/budget, preflight checklist, warnings, and checkpoint policy intent. The UI displays preflight completion separately from the live job status. Starting a plan revalidates the inputs and launches the Harpia optimizer on a background worker; progress and loss are polled from the job state.

**Checkpoint safety boundary:** Harpia writes epoch checkpoint state under the run output directory and Sia retains that directory. Cancellation is cooperative and takes effect after the active epoch checkpoint. Restarting a cancelled or failed plan enables Harpia resume. Sia verifies non-empty adapter, adapter-config, and training-report files before marking a run complete. No automatic checkpoint retention/deletion policy is implemented.

Chat inference remains independent. Starting training loads the Hugging Face base model into Harpia's CPU training runtime and updates LoRA adapter parameters; it does not modify the original base-model directory. The existing chat runtime remains GGUF-only. A separate `hf_runtime.rs` wrapper has been added for CPU Hugging Face inference using Harpia `TextGenerator`, with optional PEFT adapter merge and model-native chat-template rendering; it is not yet registered as an active Chat backend.

## Models, checkpoints, and data content

The 0.4.0 storage folders and 0.5.0 GGUF registry are foundations. Training plans live under `training/plans`; each training run's checkpoints and adapter artifacts live under `training/runs/<plan-id>`. Checkpoint retention UX remains future work. User data should not live in the installation directory.

## First launch, diagnostics, and recovery — planned

First launch should scan hardware, create local data directories, choose safe defaults, and explain limitations. Diagnostics should avoid private content; recovery must not silently delete user data.

## Release updater — planned

Use versioned GitHub Releases, verified metadata/packages, signing, backup, user approval, and rollback. Do not execute arbitrary code from the moving main branch.

## Build and CI workflow

The supported project scripts are `npm run dev` and `npm run build`; both generate platform icons before invoking Tauri. CI runs on Windows and Ubuntu, installs Node.js 22 and stable Rust with rustfmt, generates icons, runs `cargo fmt --check`, `cargo test`, and `cargo check`, and separately runs `node --check src/main.js`. CI does not currently package the desktop app or perform interactive inference smoke tests. The 0.8.0 training-preflight run **49658547355** passed frontend syntax, Windows/Ubuntu Rust formatting, unit tests, and Cargo check. For the 0.9.0 CPU LoRA branch, run **51163404962** passed frontend syntax but both platform jobs failed at Rust formatting because the training source was truncated during a formatting-only update; Rust tests and Cargo checks were skipped. The missing source tail has been restored in `ee4ff7d`, and a fresh CI run is required. For 0.6.0, initial run **49629109456** passed frontend syntax but both platform Rust jobs stopped at formatting; the formatting issue was corrected and final run **49630637631** passed. For 0.6.1 PR #4, initial run **49636972765** also exposed formatting differences; these were corrected, and final run **49639853830** passed frontend syntax plus Windows and Ubuntu formatting, Rust tests, and Cargo check. Linux CI installs the Tauri/WebKitGTK development packages listed in `.github/workflows/ci.yml`.

## Documentation lifecycle

Every update must modify this guide, `docs/CHANGELOG.md`, and a versioned technical dump. README/build instructions must match implementation. Record actual test/build outcomes; never label unrun checks as passing.


## CPU LoRA SFT execution (0.9.0 development)

A saved training plan is a preflight record. Starting a plan revalidates the plan, dataset source/prepared checksums and JSONL structure, registered HF model path and weight size, model tokenizer/chat template, and current conservative memory gate. Sia regenerates assistant-only token masks before loading weights.

Sia invokes Harpia 0.3.0 train_lora_sft from a dedicated Rust worker thread. One training job is allowed per process. The UI batch-size field maps to Harpia gradient accumulation; the runner uses Harpia default LoRA rank/alpha/target modules, cosine schedule, global norm clipping, and CPU backend. Tokenized samples are held in memory for the job; no persistent cache is created.

The Training UI polls get_training_job for job state, epoch, optimizer step, percentage, and latest loss. cancel_training sets a cooperative cancellation flag. Harpia checks stop_after only after an epoch checkpoint, so cancellation may take until the current epoch completes. Checkpoints and PEFT artifacts are written under app-data training/runs/<plan-id>. Harpia's checkpoint is used when a cancelled or failed plan is restarted.

The run exports adapter_model.safetensors, adapter_config.json, and train.json; Sia verifies these files before marking the plan complete. Adapters are loaded through the separate Hugging Face backend, not into the GGUF engine. Memory estimates are heuristic. Real trained-adapter smoke tests and packaged runtime validation remain outstanding.


## Harpia CPU Hugging Face inference foundation (0.9.0 development)

Sia pins `harpia-local = 0.3.0` alongside the training crates. `src-tauri/src/hf_runtime.rs` provides a separate CPU-only runtime wrapper. It canonicalizes the base-model and optional adapter directories, checks the PEFT adapter's required non-empty `adapter_config.json` and `adapter_model.safetensors` files, and delegates loading/LoRA merge to `TextGenerator::load_with_adapter` using CPU/F32. Generation renders the supplied Harpia `Message` sequence through the model's own chat template, tokenizes without adding a duplicate special-token layer, and bounds requested output to 1–2,048 tokens.

The module currently has tests using Harpia's generated tiny Qwen2 fixture for CPU load/generation, missing adapter artifact rejection, and invalid request bounds. These are deterministic plumbing tests with random weights; they do not establish useful language quality or validate a real trained adapter. The unified Chat integration is described below. Existing GGUF chat remains available through the same UI and inference state.


### Completed LoRA adapter discovery
The training module exposes `list_trained_adapters` to enumerate usable completed runs for later inference selection. It reads saved training plans and includes only plans with status `completed` whose `adapter_config.json`, `adapter_model.safetensors`, and `train.json` artifacts are all regular, non-empty files. It canonicalizes each run directory and rejects paths that resolve outside the managed `training/runs` root. Each record links the adapter to the base model ID/name and architecture from its training plan. The exposed `planCreatedAt` field is the plan's creation timestamp; it is not a completion timestamp. The Chat layer now consumes these records for adapter selection and model loading; GGUF chat remains supported.

Adapter artifact verification also canonicalizes each required file and requires it to remain inside the canonical run directory, preventing an adapter record from accepting artifact symlinks that point elsewhere. A unit test covers missing, valid, and empty artifact sets.


### Unified inference state and Chat selection
The Tauri inference state stores one active backend at a time: either the existing llama-rs ChatEngine for imported GGUF files or HfRuntime for a Hugging Face base model with a completed PEFT adapter. The load_hf_model command verifies that the saved conversation backend, base-model ID, and adapter ID match the selected training model and adapter record before loading. Adapter paths come from completed-run discovery, which verifies required artifacts and confines canonical paths to Sia's managed training-run directory.

The Chat toolbar retains the GGUF model selector and adds a trained-adapter selector. Selecting an adapter creates a Hugging Face conversation bound to the base-model and adapter IDs. Conversation records include a backend discriminator and optional adapter ID; serde defaults allow older conversation JSON files without these fields to load as GGUF conversations. Switching conversations unloads the active backend to avoid carrying model state across sessions.

For Hugging Face conversations, generation builds model-native Harpia messages from the system prompt and up to 80 recent saved messages when context restoration is enabled. With restoration disabled, only the system prompt and current user message are sent. Replies are appended to the local conversation store. The UI exposes a maximum-new-token limit (16–2,048, default 256), detects the model context length from config, trims oldest saved turns by actual tokenizer count, and reports per-request prompt usage and trimmed-turn count.

The new backend is CPU-only and Harpia loads FP32 weights. Tiny fixture tests do not establish that a large real model fits available memory or that a trained adapter produces useful output. Inference resource preflight is implemented as a conservative heuristic. Real trained-adapter smoke testing and packaged desktop validation remain outstanding.

## Hugging Face Chat generation controls (0.9.0 development)

The Chat workspace exposes a maximum-new-token control for the Hugging Face + LoRA backend. It defaults to 256 and accepts integer values from 16 through 2,048. The frontend validates the value before invoking `send_message`; the Rust command repeats the validation, and `HfRuntime::generate` retains its own 1–2,048 bound. The chosen value is passed to Harpia as `GenerationParams.max_new_tokens` for that request. GGUF chat ignores this value and continues to use the GGUF engine's configured generation defaults.

The existing Restore recent context checkbox remains the context-history control. When enabled, Hugging Face generation receives up to the latest 80 saved messages; when disabled, it receives only the system prompt and current user message. This is a message-count cap, not a token-budget guarantee or a control over the model's architectural context length. Prompt-token budgeting is implemented using the model tokenizer; configurable architectural context-window sizing is intentionally not offered.


## Hugging Face context-window management
When loading a Hugging Face model, Sia reads the model's `max_position_embeddings` value from `config.json` and exposes that detected architectural context length through model status. Before each generation, Sia renders the complete candidate chat using the model-native chat template and measures it with the model's tokenizer. If prompt tokens plus the selected maximum-new-token count exceed the context window, Sia removes the oldest saved user/assistant pair and measures again. The system message and current user message are preserved. If the current request cannot fit even after history is removed, Sia returns an actionable error instead of knowingly sending an overlength prompt. The context window is detected from model metadata, not user-editable; this mechanism manages prompt occupancy but cannot increase the model's actual context capacity. GGUF behavior is unchanged.


## Per-request context accounting (0.9.0 development)

The Hugging Face runtime returns a structured generation result containing response text, prompt-token count measured with the selected model tokenizer, detected context-window length, and the number of saved user/assistant turns trimmed to satisfy the prompt-plus-output budget. The Tauri `send_message` command serializes this as a camelCase result; GGUF returns the response text with context metrics unset. Chat displays the prompt/context ratio and whether history was trimmed. History trimming requires a system message, complete oldest user/assistant pairs, and the current user message; malformed role ordering is rejected rather than silently deleting arbitrary messages. The metric is prompt usage at generation start, not generated output tokens or a guarantee that the model will allocate successfully.
