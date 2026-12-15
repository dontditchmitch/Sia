# Sia

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

## Current status — 0.4.0
Implemented: Tauri 2/Rust desktop shell; on-demand OS/CPU/memory/storage inventory; selectable Efficiency, Balanced, and Performance resource-planning profiles; conservative memory budgets; CPU-thread recommendations; and inference/training memory preflight estimates; persistent local resource-profile settings; and initialized OS-specific application-data folders for settings, models, datasets, conversations, checkpoints, logs, and backups.

Not yet implemented: GPU enumeration/backend validation, enforced OS-level resource limits, automatic background pressure monitoring, model loading/inference/chat, dataset preparation/training, model library/checkpoints, and signed release updater.

Resource estimates are advisory approximations. They do not start workloads, guarantee that a model fits, or enforce CPU/memory limits. Actual usage depends on model architecture, quantization, context length, batch size, optimizer, runtime, and other applications. GPU capability remains unknown because GPU inspection is not implemented.

## Technology
- Tauri 2, Rust, HTML/CSS/JavaScript
- `sysinfo = 0.33.1` for cross-platform system inventory and memory readings
- `serde` for Tauri command serialization

## Prerequisites
Install stable Rust, Node.js/npm, and platform-specific Tauri prerequisites: https://tauri.app/start/prerequisites/

## Run
The app icon set is generated from the checked-in SVG source before starting the desktop app:
```bash
npm install
npm run dev
```

## Build
```bash
npm install
npm run build
```

To regenerate icons independently, run `npm run icons`. Generated platform icon files are build artifacts; `src-tauri/icons/sia.svg` is the maintained source.

## Local storage and settings
Sia stores settings and future user data beneath the OS-specific Tauri application-data directory, not beside the executable. Settings use a versioned JSON schema and are saved when the resource profile changes. Before replacing settings, Sia preserves a settings.json.bak copy. If settings are invalid, Sia attempts backup recovery; otherwise it uses safe defaults while preserving the original file and displaying a warning. Storage folders are initialized for settings, models, datasets, conversations, checkpoints, logs, and backups. Cloud synchronization and destructive cleanup are not implemented.

## Resource manager
Open **Settings** to choose a resource profile and refresh current system memory information. Efficiency, Balanced, and Performance adjust planning targets and suggested CPU thread counts; they do not impose operating-system limits. The workload estimator accepts a model file size and provides rough inference or training memory estimates against a conservative budget. It is an early preflight aid only—there is no model runtime or training engine connected to it yet.

## Documentation
- [Architecture and Feature Guide](docs/architecture-and-feature-guide.md)
- [Changelog](docs/CHANGELOG.md)
- [0.2.0 hardware detection update dump](docs/update-dumps/v0.2.0-hardware-detection.md)
- [0.3.0 adaptive resource management update dump](docs/update-dumps/v0.3.0-adaptive-resource-management.md)
- [0.4.0 local storage and settings update dump](docs/update-dumps/v0.4.0-local-storage-and-settings.md)

The public GitHub repository is the source of truth. Client updates will use verified, versioned GitHub Releases—not arbitrary code from the moving main branch.

No license has been selected yet. Public visibility does not itself grant reuse rights.
