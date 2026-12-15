# Changelog

## [0.2.0] - 2026-12-15
### Added
- On-demand Rust-backed system inventory via Tauri.
- OS, CPU, architecture, core counts, runtime CPU features, memory, and storage volume reporting.
- Settings hardware scan UI and explicit GPU-not-inspected status.
- System detection unit tests.
### Changed
- Updated application/package version and documentation.
### Limitations
- GPU enumeration/backend validation and adaptive resource management are not implemented.
- Hardware values are point-in-time inventory, not workload-fit estimates.
- Build and runtime verification were not performed in this environment.

## [0.1.0] - 2026-12-15
### Added
- Initial Tauri 2/Rust desktop scaffold, responsive navigation, and project documentation.

[0.2.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.2.0
[0.1.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.1.0
