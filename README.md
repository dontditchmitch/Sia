# Sia

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

## Current status — 0.5.0

Implemented: Tauri 2/Rust desktop shell; on-demand OS/CPU/memory/storage inventory; selectable Efficiency, Balanced, and Performance resource-planning profiles; conservative memory budgets; CPU-thread recommendations; inference/training preflight estimates; persistent local resource-profile settings; initialized OS-specific application-data folders; and a local GGUF model library with import validation, metadata inspection, and a persistent model registry.

Not yet implemented: model weight loading or inference, chat generation, tokenizer/runtime integration, GPU enumeration/backend validation, enforced OS-level resource limits, automatic background pressure monitoring, dataset preparation/training, checkpoints, and signed release updater.

## Model library (0.5.0)

Open **Models** and enter the full path to a local .gguf file. Sia accepts GGUF version 2 and 3 files, validates the header and bounded metadata fields, requires a declared model architecture, and copies the model into the operating-system application-data directory. The original source file is left unchanged. Sia records the display name, architecture, file type when available, parameter count when available, file size, local path, and import timestamp in a versioned JSON registry.

Model files are not uploaded or executed during import. Metadata is treated as untrusted data. The library currently supports GGUF only; other formats and remote downloads are not implemented. Importing and cataloging a model does not mean it is ready to run. Actual model loading, tokenizer/runtime integration, and text generation are the next milestone.

## Technology

- Tauri 2, Rust, HTML/CSS/JavaScript
- sysinfo 0.33.1 for cross-platform system inventory and memory readings
- serde and serde_json for Tauri command serialization and local metadata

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

To regenerate icons independently, run npm run icons. Generated platform icon files are build artifacts; src-tauri/icons/sia.svg is the maintained source.

## Local storage and settings

Sia stores settings and user data beneath the OS-specific Tauri application-data directory, not beside the executable. Settings use a versioned JSON schema and are saved when the resource profile changes. Before replacing settings, Sia preserves a settings.json.bak copy. If settings are invalid, Sia attempts backup recovery; otherwise it uses safe defaults while preserving the original file and displaying a warning.

Storage folders are initialized for settings, models, datasets, conversations, checkpoints, logs, and backups. Imported GGUF model files are copied into the local models folder; model metadata is stored in models/registry.json. Cloud synchronization and destructive cleanup are not implemented.

## Resource manager

Open **Settings** to choose a resource profile and refresh current system memory information. Efficiency, Balanced, and Performance adjust planning targets and suggested CPU thread counts; they do not impose operating-system limits. The workload estimator accepts a model file size and provides rough inference or training memory estimates against a conservative budget. It is an early preflight aid only.

Resource estimates are advisory approximations. They do not guarantee that a model fits or start workloads. Actual usage depends on model architecture, quantization, context length, batch size, optimizer, runtime, and other applications. GPU capability remains unknown because GPU inspection is not implemented.

## Documentation

- Architecture and Feature Guide (docs/architecture-and-feature-guide.md)
- Changelog (docs/CHANGELOG.md)
- 0.2.0 hardware detection update dump (docs/update-dumps/v0.2.0-hardware-detection.md)
- 0.3.0 adaptive resource management update dump (docs/update-dumps/v0.3.0-adaptive-resource-management.md)
- 0.4.0 local storage and settings update dump (docs/update-dumps/v0.4.0-local-storage-and-settings.md)
- 0.5.0 initial model engine update dump (docs/update-dumps/v0.5.0-initial-model-engine.md)

The public GitHub repository is the source of truth. Client updates will use verified, versioned GitHub Releases—not arbitrary code from the moving main branch.

No license has been selected yet. Public visibility does not itself grant reuse rights.
