# Changelog

## [0.9.0] - In development
### Added
- Separate local Hugging Face training-model registry at `training/models.json`; GGUF inference registry remains unchanged.
- Register and list Llama/Qwen2 causal-LM model directories after revalidating config, tokenizer metadata, safetensors shards, and resource estimates.
- Training preflight now resolves the selected base model from the HF training registry and rejects GGUF-only model IDs; model weight size is rechecked against registration.
- Training workspace base-model selector now lists registered HF training models, with an explicit Add to training library action.
### Changed
- Training model registrations reference canonical local directories without copying or modifying large model files. Moving/deleting the source directory invalidates the registration.
- Model-aware training-data tokenization preview using the selected HF tokenizer and model-provided Jinja chat template, with assistant-only loss masks, explicit left truncation, and sample/token safety caps.
- Tauri command and Training UI action to preview token counts, trainable assistant tokens, skipped samples, and truncations.
- Tokenization preview now consumes the exact verified in-memory dataset snapshot, avoiding a second read after checksum validation.
- Added tokenizer regression tests proving assistant-only loss masks and that left truncation retains assistant targets.
- Pinned candidate CPU LoRA SFT and data dependencies: `harpia-train 0.3.0` and `harpia-data 0.3.0`.
- Read-only Hugging Face training-model inspection for Llama/Qwen2 causal-LM directories with tokenizer metadata and safetensors shards.
- Conservative CPU fine-tuning memory estimate checked against the selected resource profile and currently available memory.
- Prepared JSONL parser wired into dataset preflight after manifest checksum/size verification. It validates schema version, UTF-8, conversation IDs, user/assistant roles, non-empty bounded message text, dataset/line/count caps, and manifest count consistency.
- Dataset source/prepared artifact sizes are checked against manifest metadata and hard byte caps before reading the files into memory.
- Parser tests for multiple records and turns, CRLF boundaries, missing assistant targets, unsupported roles, empty assistant content, malformed JSON, and empty input.
- Updated README, architecture guide, changelog, and the 0.9.0 update dump as the branch evolved.

### CPU LoRA execution
- Added start_training, get_training_job, and cancel_training Tauri commands. A single CPU training job runs on a dedicated background thread; concurrent jobs are rejected.
- Start revalidates the saved plan, dataset manifest/checksums and prepared JSONL, registered Hugging Face model, tokenizer, chat template, and conservative memory gate before training.
- Rebuilds assistant-only tokenized samples and calls Harpia 0.3.0 train_lora_sft with configured learning rate, gradient accumulation, sequence length, cosine schedule, clipping, and CPU backend.
- UI polls live epoch/step/progress/loss and supports cancellation between epoch checkpoints. Cancellation is not immediate during an optimizer step or epoch.
- Harpia writes resumable epoch checkpoint state and PEFT adapter files to training/runs/<plan-id>; Sia verifies required adapter/config/report files before marking a run completed.
- Restarting a cancelled or failed plan resumes from the last available Harpia checkpoint. Adapter loading into GGUF chat is not included.

### Backend findings and limitations
- Harpia documents Llama/Qwen2 decoder SFT using tokenized samples with assistant-only loss masks and a progress callback.
- Source inspection of Harpia 0.3.0 LoRA implementation shows configured LoRA dropout is passed into the training decoder and optimizer state is saved/restored at epoch boundaries. This conflicts with the crate-level overview, so Sia needs dependency-level regression tests before exposing guarantees.
- Harpia's `stop_after` is epoch-granular, not immediate mid-batch cancellation.
- Harpia 0.3.0 exposes `harpia_local::TextGenerator::load_with_adapter`; Sia integrates this as a separate CPU/F32 Hugging Face + LoRA Chat backend while retaining the existing `llama-rs` GGUF path.
- No persistent token cache is implemented; tokenized samples are held in memory for a training job. Real-model smoke tests and packaged desktop validation remain pending.
- The model memory estimate is heuristic and cannot guarantee that training will fit, especially on 4 GB systems. CI run 49829792371 caught one additional rustfmt layout difference in the message conversion iterator; corrected in commit 5a1cb73cc965686a3299056753ca9ee62f2dea84. A newer CI run must validate the full tokenization implementation. CI run 49830374944 found one final rustfmt expansion in the long-conversation test fixture; corrected in commit ff1ec9056b33aed123becdeb06c3e8b3ff17e783. CI run 49830087988 also caught import-list wrapping; the exact rustfmt layout is now committed in 148c3ae7f9ea31228ab3ea736af2e3d629f8eb17. CI run 49830644129 found the same required expansion for the short assistant-mask test message literals; corrected in commit d7c8fa61b0ebf962c03a81d7dc43c9609ed4bb5a.

### Verification
- CI run **49830920644** for the tokenizer implementation passed frontend syntax and Windows/Ubuntu `cargo fmt --check`; Windows and Ubuntu Rust tests were still running at last poll, and Cargo checks had not started.
- CI run **49831422194** for the latest branch head is in progress. Its frontend syntax and Rust formatting/test/Cargo results are not yet confirmed.
- Earlier runs failed at rustfmt during iterative development; each identified formatting difference was corrected and documented. No successful Rust test result, Cargo check, real-model training, or adapter inference smoke test is claimed.


### Hugging Face runtime test correction (2026-12-24)
- Latest cross-platform CI reached and executed all 44 Rust unit tests; frontend syntax and Rust formatting passed on Windows and Ubuntu.
- One deterministic tiny-Qwen2 generation test failed because its fixture supplied only a user message, while the new runtime correctly requires a system message followed by the current user message. This was a test-fixture mismatch, not a model-runtime failure.
- Updated the fixture to provide the required system + user message sequence. Fresh CI must confirm the correction; no successful rerun is claimed yet.

## [0.8.0] - In development
### Added
- Training workspace for selecting an integrity-verified prepared dataset and a locally managed GGUF base model.
- Validated training configuration: epochs, batch size, power-of-two sequence length, learning rate, and checkpoint interval.
- Training preflight plans persisted under app-data `training/plans`, with model/dataset identity, configuration, memory estimate, resource budget, completed preflight checks, and warnings.
- Dataset source/prepared artifact checksum and size revalidation before plan creation.
- Model registry and managed-path verification before plan creation.
- Checkpoint directory write/flush probe that is removed immediately; no checkpoint artifact is created.
- Training plan history and preflight checklist UI.
### Safety and boundaries
- This is configuration and preflight only. No training process, optimizer, gradient calculation, model-weight update, simulated progress, or checkpoint creation is implemented.
- Plans exceeding the current advisory memory budget are saved as blocked, not marked ready.
- Memory estimates are heuristic and depend on model file size, batch size, and sequence length; they are not a runtime guarantee.
- Future checkpoint policy is documented as staged writes, flush/sync, atomic publication, and preservation of the previous valid checkpoint. Actual checkpoint serialization, recovery, and retention are not implemented.
### Verification
- GitHub Actions run **49658547355** passed frontend syntax and Windows/Ubuntu Rust formatting, unit tests, and Cargo check. No local Rust build, packaged desktop build, or interactive runtime test is claimed.

## [0.7.0] - 2026-12-15
### Added
- Local JSON conversation import, read-only preview and validation, normalized JSONL preparation, and dataset library listing.
- Original JSON preservation, per-dataset manifests, source/prepared checksums, and integrity verification.
### Safety and boundaries
- Preparation is separate from preview and never starts training or changes model weights.
- FNV-1a checksums detect accidental changes but are not cryptographic signatures.
### Verification
- GitHub Actions run **49654084133** passed frontend syntax and Windows/Ubuntu Rust formatting, unit tests, and Cargo check.


## [0.6.2] - 2026-12-15
### Added
- Optional restoration of recent saved conversation turns when loading a model, enabled by default and user-controllable in Chat.
- Tokenizer-measured context budgeting using the model's actual formatted first-turn prompt, with configured generation reserve, 128-token next-message reserve, and a maximum of 40 recent turns.
- Model status reports restored turns, omitted turns, and measured prompt tokens.
### Behavior and boundaries
- The saved transcript is represented as a clearly marked reference transcript in the system prompt; this is not native alternating-role replay into the runtime chat template.
- Only complete user/assistant pairs are eligible; oldest turns are omitted first when the token budget is exceeded.
- Context restoration does not train or modify model weights. Disabling it starts with the base Sia system prompt and fresh runtime context.
- The 128-token input reserve is a planning allowance, not a hard cap on user message tokens; very long new messages may still trigger the runtime's own context trimming.
### Verification
- PR #5 head `9a2ff294fc6b1469fa7471f49af53d02ef4b9370` passed GitHub Actions run **49645674130**: frontend syntax, Windows and Ubuntu Rust formatting, unit tests, and Cargo check.
- PR #5 was squash-merged into main (merge commit 59435ad0f69e732f6be690475e3944a45aa5c08a). No local Rust formatting, test, build, packaged desktop, or real-model smoke-test result is claimed.

## [0.6.1] - 2026-12-15
### Added
- Version-1 local conversation documents in the application-data conversations folder, with model identity, timestamps, title, and ordered user/assistant turns.
- Conversation creation, listing, loading, and atomic persistence after successful inference turns.
- Chat history selector and New chat action; saved transcripts remain available after restart.
- Explicit UI messaging that saved transcript display does not restore the model's prior token context.
### Safety and boundaries
- Conversation files are separate from datasets and training workflows; chat never changes model weights.
- Conversation IDs are validated before filesystem access; message roles and sizes are checked when reading persisted data.
- Only completed user/assistant turns are persisted. If generation or persistence fails, the UI reports the failure.
- Replaced conversation files retain one previous `.json.bak` copy; reads fall back to that copy if the primary document is missing.
- No conversation deletion, rename, export/import, or cross-device sync is included.
### Verification
- Initial CI run **49636972765** passed frontend syntax but failed both Windows and Ubuntu Rust jobs at `cargo fmt --check` because the two new Rust files were not rustfmt-formatted; Rust tests and Cargo check were skipped.
- Applied rustfmt to both files. Final PR CI run **49639853830** passed frontend syntax, Windows and Ubuntu formatting, Rust unit tests, and Cargo check.
- PR #4 was squash-merged into main with merge commit `f6f76c06dbb3b73c377dce76039b9ba4ce389ad6`.


## [0.6.0] - 2026-12-15
### Added
- CPU-only local GGUF inference through pinned `llama-rs 0.24.0` with default features disabled.
- Tauri model load, message generation, unload, and status commands.
- A persistent in-process chat engine for the current app session, using runtime tokenizer and GGUF chat-template handling.
- A responsive Chat interface for selecting an imported model, loading/unloading it, sending messages, and displaying assistant replies.
- Blocking inference tasks run away from the UI event loop.
### Changed
- Bumped Cargo, frontend package, and Tauri bundle versions to 0.6.0.
- Replaced the 0.5.0 Chat placeholder with the first local inference workflow.
### Limitations
- CPU backend only; GPU backends are not enabled.
- Replies are returned as complete messages; token streaming and stop-generation controls are not implemented.
- Chat context is held in memory for the active app session only; persistent conversation history is not implemented.
- Initial fixed limits: 1,024-token context and 128 generated tokens per turn.
- Only models supported by the selected inference runtime will load; a successful GGUF import does not guarantee architecture/tensor compatibility.
- No training, dataset preparation, checkpoint workflow, remote model downloads, or packaged desktop inference smoke test is included.
### Verification
- PR #3 merged into `main` with merge commit `1b8993fb02f2f9af912c360a2eb1c4f7e18663ff`.
- Initial CI run **49629109456** completed with frontend syntax passing but both Windows and Ubuntu Rust jobs failing at `cargo fmt --check`; the same single formatting difference in `inference.rs` caused both failures, so Rust tests and Cargo check were skipped.
- Corrected formatting on the feature branch; final PR CI run **49630637631** passed frontend syntax and Windows/Ubuntu Rust formatting, unit tests, and Cargo check.
- PR CI is the validation evidence; no local Rust formatting, tests, or build result is claimed.
- A true end-to-end inference test against a compatible real GGUF model remains outstanding and is not part of the existing automated workflow.

## [0.5.0] - 2026-12-15
### Added
- Local GGUF model import service with format/version/header validation and bounded metadata parsing.
- Persistent version-1 model registry stored in the app-data models directory.
- Model metadata records for display name, architecture, file type, parameter count, file size, local copy path, and import timestamp.
- Models view for importing a local GGUF file by path and reviewing the imported model library.
- Rust tests for valid metadata parsing, malformed headers, unsupported GGUF versions, excessive nested metadata arrays, import persistence, and extension rejection.
- Maximum nesting depth for recursive GGUF metadata arrays to prevent stack-exhaustion inputs.
### Changed
- Bumped application, Tauri bundle, and Rust package version to 0.5.0.
- Updated Chat and Models navigation to reflect the implemented model-library foundation.
- Corrected the 0.4.0 limitation record: cross-platform CI passed; packaged desktop build and interactive runtime behavior were not exercised.
- Expanded setup, run/build, data backup, validation-status, and model-parser-boundary documentation.
### Limitations
- Model files are copied locally; no remote download, upload, model deletion, provenance/signature validation, or non-GGUF format support is implemented.
- GGUF import/cataloging does not load model weights or provide inference; the CPU-first inference integration is introduced in 0.6.0.
- The parser validates the GGUF header and bounded metadata; it does not fully validate tensor descriptors or tensor payload integrity.
- Registry writes are designed for the single-user desktop flow and are not serialized against concurrent import commands.
### Verification
- GitHub Actions run **49626275945** passed on Windows and Ubuntu: icon generation, Rust formatting, Rust unit tests, Cargo check, and frontend syntax.
- After documentation synchronization, run **49626947141** also passed all three jobs: Ubuntu Rust checks, Windows Rust checks, and frontend syntax.
- PR #2 was squash-merged into `main`; merge commit `5ea23ad0ad0162421e17a0e38420dae094ee43e0`.
- Full packaged Tauri desktop builds and interactive runtime behavior were not covered by CI; no local Rust build/test result is claimed.

## [0.4.0] - 2026-12-15
### Added
- OS-specific local application-data storage layout with separate settings, models, datasets, conversations, checkpoints, logs, and backups directories.
- Version-1 JSON settings schema with validation and persistent resource-profile preference.
- Settings replacement through a temporary file, preserving the prior settings document as a backup.
- Invalid-settings recovery that attempts the backup and otherwise falls back to safe defaults without deleting the original invalid file.
- Settings UI storage-location overview and visible recovery warnings.
- Rust tests for settings validation/defaults, round-trip persistence and backup recovery, and directory initialization.
### Changed
- Bumped application, Tauri bundle, and Rust package version to 0.4.0.
- Resource profile now loads on startup and saves when changed.
### Limitations
- Storage directories are foundations; model, dataset, conversation, checkpoint, and log content workflows are not implemented.
- No cloud synchronization, data deletion/cleanup UI, or general schema migration framework is implemented.
- CI validated settings tests and compilation on Windows and Ubuntu. The workflow does not run a full packaged Tauri desktop build or exercise interactive runtime behavior.
### Verification
- GitHub Actions run 49621574199 passed on Windows and Ubuntu: icon generation, Rust formatting, Rust unit tests, and Cargo check all succeeded. Frontend syntax validation also passed.

## [0.3.0] - 2026-12-15
### Added
- Efficiency, Balanced, and Performance resource-planning profiles with hardware-based recommendations.
- Conservative available-memory budgets and suggested CPU thread counts.
- Inference and training workload memory preflight estimates based on user-entered model file size.
- Resource manager UI with profile selection, live-on-request status refresh, estimate assumptions, and fit warnings.
- Rust unit tests for profile ordering, budget bounds, and invalid estimator inputs.
### Changed
- Bumped application, Tauri bundle, and Rust package version to 0.3.0.
- Reworked Settings into resource management and workload preflight panels.
### Limitations
- Profiles are advisory planning targets; no OS-level CPU or memory enforcement is implemented.
- Resource status refresh is user-triggered/profile-triggered, not continuous background monitoring.
- Estimates are coarse approximations and do not know model architecture, context length, batch size, optimizer, quantization, or runtime details.
- GPU inspection/backend validation, model inference, and training are not implemented.

## [0.2.0] - 2026-12-15
### Added
- On-demand Rust-backed system inventory via Tauri: OS, CPU, architecture, core counts, CPU features, memory, and storage volumes.
- Settings hardware scan UI with explicit GPU-not-inspected status.
- System detection unit tests.
- Cross-platform GitHub Actions checks for Rust formatting/tests/build checks and frontend JavaScript syntax.
- Scalable Sia SVG icon source and repeatable platform icon generation through the Tauri CLI.
### Changed
- Updated application/package version and project documentation.
- Development and production scripts now generate platform icons before launching/building.
- CI installs the Tauri CLI and generates icons before Rust compilation, avoiding missing default icon asset failures.
### Verification
- Corrected CI run 49604323501 passed frontend syntax, Rust formatting, Rust tests, and Cargo check on Ubuntu and Windows.

## [0.1.0] - 2026-12-15
### Added
- Initial Tauri 2/Rust desktop scaffold, responsive navigation, and project documentation.

[0.6.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.6.0
[0.5.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.5.0
[0.4.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.4.0
[0.3.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.3.0
[0.2.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.2.0
[0.1.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.1.0


### CI and recovery follow-up (2026-12-22)
- CI now triggers on pushes to `0.9.0-cpu-lora-training` as well as `main`; pull requests targeting `main` remain covered.
- Run **51163404962** reached Windows and Ubuntu jobs but failed before Rust tests/Cargo checks because `training.rs` was syntactically truncated during a formatting-only file update. Restored the missing test and model-inspection sections in commit `ee4ff7d`; a fresh CI run is required.
- Frontend syntax passed in run **51163404962**. Rust tests and Cargo checks were skipped; no passing Rust validation is claimed.
- Persisted the selected resource profile with each training plan and re-evaluate its safe memory budget at start time; legacy plan files default to the balanced profile.

### Source recovery correction (2026-12-22)
- The first restoration of `training.rs` still omitted the closing fields and delimiters of `inspect_training_model`, so the fresh Windows and Ubuntu runs failed at `cargo fmt` before tests or Cargo checks.
- Restored the exact function tail from the preceding verified branch revision in commit `fbeae08`. Fresh CI is required; Rust validation remains unconfirmed.

### Rust formatting follow-up (2026-12-22)
- The corrected source parsed, but CI's formatting check found two rustfmt-only differences in `training.rs` (an extra blank line and a wrapped mutex-lock expression). Both were corrected in commit `2bda04b`.
- The latest CI run had frontend syntax passing; Rust tests and Cargo checks were skipped because formatting failed. A fresh run against `2bda04b` is required.

### Cross-platform CI verification (2026-12-22)
- GitHub Actions run **51176520044** completed successfully for PR #6 at head `42c441bf37b8064d546d71cd4e6844484188dc2a`.
- Frontend syntax, Windows and Ubuntu `cargo fmt --check`, Rust unit tests, and Cargo application checks all passed.
- This resolves the formatting/source-recovery CI failures recorded above. It does not validate a packaged desktop build, actual CPU training against a real Hugging Face model, adapter inference, or checkpoint recovery at runtime.
- PR #6 remains a draft; no merge to `main` was performed.

### Hugging Face inference foundation (2026-12-22)
- Added pinned `harpia-local 0.3.0` dependency and an isolated CPU Hugging Face inference wrapper supporting Llama/Qwen2 base directories with optional PEFT LoRA adapter loading.
- Added validation for canonical model/adapter directories, required adapter artifacts, chat-template rendering, tokenization, and bounded generation length.
- Added tiny Qwen2 CPU runtime tests for load/generation and invalid adapter/request handling. These tests await CI on the new commits.
- The runtime wrapper was initially isolated; the subsequent Chat integration is recorded below. Real trained-adapter validation remains outstanding.

### Completed-adapter discovery (2026-12-22)
- Added the `list_trained_adapters` Tauri command. It lists only training plans marked completed whose adapter configuration, adapter weights, and training report are present and non-empty.
- Adapter paths are canonicalized and constrained to Sia's managed `training/runs` directory before being exposed to the frontend.
- The discovery API is now used by the Chat adapter selector and load command. The timestamp currently exposed is the plan creation time, not a measured completion time.
- CI for this change is pending.

- Hardened completed-adapter discovery by canonicalizing each required artifact and rejecting symlinked files that resolve outside the run directory; added a unit test for missing, valid, and empty artifacts.

### Unified GGUF / Hugging Face Chat integration (2026-12-22)
- Replaced the single-engine inference payload with a backend enum that retains the existing llama-rs GGUF engine and can also hold the Harpia Hugging Face runtime.
- Added Tauri commands to create adapter-bound conversations and load a registered Hugging Face base model with a completed LoRA adapter.
- Chat now lists completed adapters, creates a conversation bound to the base-model and adapter IDs, and loads the selected backend. GGUF selection and loading remain available.
- Conversation records now persist a backend discriminator and optional adapter ID. Existing records without these fields deserialize as GGUF conversations.
- Hugging Face generation replays up to the latest 80 saved messages when context restoration is enabled; otherwise it starts from the system prompt plus the new message. Generation is bounded to 256 new tokens in the current Chat integration.
- The integration is awaiting Windows/Ubuntu CI. A real trained-adapter smoke test and packaged desktop validation are still required before PR #6 can be considered merge-ready.

- Added a regression test confirming legacy conversation JSON without backend/adapter fields defaults to the GGUF backend.
- Follow-up CI passed frontend syntax, Ubuntu formatting/tests/build checks, and Windows formatting, but Windows tests exposed a path-normalization bug in completed-adapter artifact validation. The validator now canonicalizes the run directory before checking canonical artifact paths.
- The follow-up CI runs for the path fix and documentation commits all passed: frontend syntax, Windows formatting/tests/Cargo check, and Ubuntu formatting/tests/Cargo check.
- Added a Hugging Face CPU inference memory admission check: estimate FP32 weight expansion, adapter weights, and 1.5 GiB runtime overhead; compare against both safe profile budget and current available memory; repeat the check immediately before model loading. Added unit tests for estimate arithmetic, overflow saturation, and both budget boundaries.


### Chat generation controls follow-up (2026-12-23)
- Added a Chat setting for Hugging Face + LoRA maximum output tokens, default 256 and bounded to 16–2,048.
- Passed the selected limit through the Tauri `send_message` command to Harpia generation; Rust validates the range independently of frontend validation.
- Retained the Restore recent context toggle (up to 80 saved messages); documented that it is not a model context-window/token-budget control.
- GGUF generation behavior remains unchanged and continues to use runtime defaults.


### Token-aware Hugging Face context management (2026-12-23)
- Detects the Hugging Face model's architectural context length from `config.json` (`max_position_embeddings`) and reports it in model status.
- Measures the rendered prompt with the loaded model's tokenizer before generation.
- Automatically removes the oldest saved user/assistant turns until prompt plus requested output fits; preserves the system prompt and current user message.
- Rejects a request that still exceeds the context window after saved history is removed, with a diagnostic to shorten the message or reduce output length.
- GGUF inference behavior is unchanged. This does not expand the model's context capacity.

- CI follow-up (2026-12-23): initial context-management runs failed only at `cargo fmt --check`; frontend syntax passed, while Rust tests/Cargo checks were skipped. Applied the exact rustfmt layout correction in commit `16a53ba`. Fresh cross-platform CI is required.


### Live Hugging Face context feedback (2026-12-23)
- Hugging Face generation now returns prompt token usage, the detected context-window length, and the number of oldest saved turns trimmed to fit the request.
- Chat displays `prompt tokens / context tokens` after a successful HF generation and reports whether history was automatically trimmed.
- Added validation that restored history begins with the system message, ends with the current user message, and contains complete oldest user/assistant pairs before trimming; malformed role ordering returns a diagnostic.
- `send_message` now returns a structured camelCase result for both backends. GGUF response text remains available as `text`; HF-only context metrics are null for GGUF.
- Cross-platform CI for this change is pending. Real-model/adapter smoke testing remains outstanding.

- Follow-up review made role-boundary checks borrow role values rather than moving them from messages; architecture and README status text was also synchronized with the already-integrated Hugging Face backend. CI for the complete context-feedback update remains pending.

- CI on the initial context-feedback commits failed at `cargo fmt --check` on both Windows and Ubuntu. Frontend syntax passed; Rust tests and Cargo checks were skipped by the workflow gate. Applied the exact rustfmt line-wrapping changes in `006e094` and `69a09b0`; fresh CI is required before considering the update validated.
