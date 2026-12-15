# Changelog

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
### Limitations
- GPU enumeration/backend validation and adaptive resource management are not implemented.
- Hardware values are point-in-time inventory, not workload-fit estimates.
- CI verification of the icon-generation correction is pending; no successful build/test result is claimed.

## [0.1.0] - 2026-12-15
### Added
- Initial Tauri 2/Rust desktop scaffold, responsive navigation, and project documentation.

[0.2.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.2.0
[0.1.0]: https://github.com/dontditchmitch/Sia/releases/tag/v0.1.0
