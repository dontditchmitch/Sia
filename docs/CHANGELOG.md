# Changelog

## [0.9.0] - In development
### Added
- CRLF boundary coverage for prepared JSONL parsing, in addition to LF-delimited multi-record coverage.
- Prepared JSONL validation after manifest checksum/size verification: schema, UTF-8, conversation IDs, allowed roles, non-empty bounded message text, dataset/line/count limits, and manifest count consistency.
- Unit coverage for multiple JSONL records/turns, missing assistant targets, unsupported roles, empty assistant content, malformed JSON, and empty data.
### Verification status
- The first parser CI attempt (**49826591335**) failed at Rust parsing because byte delimiters were over-escaped in two literals. Corrected both delimiters in commit `344e4b586e749d37142fdd006b4c07462379af7c`; fresh CI is required. No Rust tests or Cargo check have passed for the parser yet.

## [0.9.0] - In development
### Added / investigated
- Confirmed the prepared dataset JSONL contract: one object per line with `schemaVersion`, `conversationId`, and ordered `messages[{role, content}]` entries for user/assistant turns.
- Verified Harpia 0.3.0 public API documentation for Jinja chat-template rendering, assistant spans, token-level loss masks, tokenized samples, and `train_lora_sft` progress callback shape.
- Corrected remaining rustfmt differences in `training.rs` after CI exposed them.
### Verification status
- CI run **49825426930**: frontend syntax passed; Windows and Ubuntu Rust jobs failed at `cargo fmt --check`. Rust tests and Cargo check were skipped. The failing diff was limited to whitespace and line wrapping in the newly added training-model inspection code.
- Formatting correction pushed in commit `5eb709697b7f2c04994252981c16857e5cf019f0`; fresh CI is still required.
### Limitations
- No dataset tokenization, training invocation, adapter export, Sia checkpoint lifecycle, or real-model smoke test is implemented or verified.
- Harpia's public docs show a discrepancy between its crate overview (optimizer moments not checkpointed) and checkpoint-module summary (optimizer state included); Sia will not promise optimizer-state resume until the 0.3.0 implementation is inspected and tested.


### Added
- Pinned candidate CPU LoRA SFT backend dependencies: `harpia-train 0.3.0` and `harpia-data 0.3.0`; the training crate itself depends on the required tokenizer library.
- Backend compatibility research recorded: Harpia's documented Llama/Qwen2 SFT API accepts tokenized samples with assistant-only loss masks and can export PEFT adapters.
### Limitations and integration boundary
- Dependency selection is not training integration. Sia does not yet call the backend, tokenize prepared JSONL for training, execute optimizer steps, report live progress, or create Sia-managed checkpoints.
- Harpia 0.3.0 documents Rust 1.94 as its MSRV (Candle 0.11); the CI uses latest stable Rust.
- Harpia's crate-level overview conflicts with its LoRA implementation: the 0.3.0 source passes configured LoRA dropout into the training decoder and saves/restores optimizer state at epoch boundaries when resume is enabled. Sia must test these behaviors against the pinned crate before exposing them as user-facing guarantees. Harpia stop_after is epoch-granular.
- The adapter-to-chat bridge remains unresolved: the harpia-local 0.3.0 package page currently describes that crate as planned with no API, despite indexed API pages. Sia has not integrated an adapter-capable inference runtime; the existing llama-rs chat path remains GGUF-based.
- No compile, test, model-run, or performance result is claimed for the newly added backend dependencies yet.


### Added
- Separate Hugging Face training-model directory inspection for Llama and Qwen2 causal language models, requiring tokenizer metadata and safetensors weights.
- Conservative CPU fine-tuning memory gate that compares the estimate with both the selected profile budget and currently available memory.
- Training-model inspection is read-only and keeps Hugging Face training inputs separate from the GGUF inference library.
### Limitations
- This step does not execute LoRA training, tokenize prepared JSONL, create adapters, stream training progress, or produce checkpoints. The pre-existing training-plan flow remains preflight-only.
- The memory estimate is heuristic and cannot guarantee that a run will fit.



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
