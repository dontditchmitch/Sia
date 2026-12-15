# Sia

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

## Current status — 0.2.0
Implemented: Tauri 2/Rust desktop shell; responsive navigation; on-demand system inventory for OS, CPU, architecture, core counts, runtime CPU feature flags, memory, and storage volumes.

Not yet implemented: GPU enumeration/backend validation, adaptive resource management, model loading/inference/chat, dataset preparation/training, model library/checkpoints, and signed release updater.

Hardware inventory is a point-in-time snapshot, not a workload-fit guarantee. GPU status explicitly means not inspected by this release.

## Technology
- Tauri 2, Rust, HTML/CSS/JavaScript
- `sysinfo` for cross-platform system inventory

## Prerequisites
Install stable Rust, Node.js/npm, and platform-specific Tauri prerequisites: https://tauri.app/start/prerequisites/

## Run
The app icon set is generated from the checked-in SVG source before starting the desktop app:
```bash
npm install
npm run dev
``

## Build
```bash
npm install
npm run build
``

To regenerate icons independently, run `npm run icons`. Generated platform icon files are build artifacts; `src-tauri/icons/sia.svg` is the maintained source.

## Documentation
- [Architecture and Feature Guide](docs/architecture-and-feature-guide.md)
- [Changelog](docs/CHANGELOG.md)
- [0.2.0 technical update dump](docs/update-dumps/v0.2.0-hardware-detection.md)

The public GitHub repository is the source of truth. Client updates will use verified, versioned GitHub Releases—not arbitrary code from the moving main branch.

No license has been selected yet. Public visibility does not itself grant reuse rights.
