# Changelog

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

[0.3.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.3.0
[0.2.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.2.0
[0.1.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.1.0
