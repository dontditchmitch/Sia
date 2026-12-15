# Changelog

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
- GGUF import/cataloging does not load model weights or provide inference/chat. CPU-first runtime integration and token generation are planned for 0.6.0.
- The parser validates the GGUF header and bounded metadata; it does not fully validate tensor descriptors or tensor payload integrity.
- Registry writes are designed for the single-user desktop flow and are not serialized against concurrent import commands.
### Verification
- GitHub Actions run **49626275945** is the current validation run for the latest branch head. It was still in progress at the time of this update; no pass/fail result is claimed.
- Required checks: Windows and Ubuntu icon generation, Rust formatting, Rust unit tests, Cargo check, and frontend JavaScript syntax.
- No local Rust formatter, test, or build result is claimed. Full packaged Tauri desktop builds and interactive runtime behavior are not covered by this CI workflow.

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
- GitHub Actions run **49621574199** passed on Windows and Ubuntu: icon generation, Rust formatting, Rust unit tests, and Cargo check all succeeded. Frontend syntax validation also passed.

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

[0.5.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.5.0
[0.4.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.4.0
[0.3.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.3.0
[0.2.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.2.0
[0.1.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.1.0
