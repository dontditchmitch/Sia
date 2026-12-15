# Changelog

## [0.2.0] - 2026-12-15
### Added
- On-demand Rust-backed system inventory via Tauri: OS, CPU, architecture, core counts, CPU features, memory, and storage volumes.
- Settings hardware scan UI with explicit GPU-not-inspected status.
- System detection unit tests.
- Cross-platform GitHub Actions checks for Rust formatting/tests/build checks and frontend JavaScript syntax.
### Changed
- Updated application/package version and project documentation.
### Limitations
- GPU enumeration/backend validation and adaptive resource management are not implemented.
- Hardware values are point-in-time inventory, not workload-fit estimates.
- CI results are pending; no local build/runtime verification was performed here.

## [0.1.0] - 2026-12-15
### Added
- Initial Tauri 2/Rust desktop scaffold, responsive navigation, and project documentation.

[0.2.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.2.0
[0.1.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.1.0
