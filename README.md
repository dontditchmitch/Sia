# Sia

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

## Current status — 0.5.0

Implemented: Tauri 2/Rust desktop shell; on-demand OS/CPU/memory/storage inventory; selectable Efficiency, Balanced, and Performance resource-planning profiles; conservative memory budgets; CPU-thread recommendations; inference/training preflight estimates; persistent local resource-profile settings; initialized OS-specific application-data folders; and a local GGUF model library with import validation, metadata inspection, and a persistent model registry.

Not yet implemented: model weight loading or inference, chat generation, tokenizer/runtime integration, GPU enumeration/backend validation, enforced OS-level resource limits, automatic background pressure monitoring, dataset preparation/training, checkpoints, and signed release updater.

## Model library (0.5.0)

Open **Models** and enter the full path to a local `.gguf` file. Sia accepts GGUF version 2 and 3 files, validates the magic header, supported version, bounded header/metadata fields, and required model architecture metadata, then copies the model into the operating-system application-data directory. The original source file is left unchanged.

The registry records the display name, architecture, file type and parameter count when available, file size, local copy path, and import timestamp. This is bounded header/metadata validation—not a complete integrity check of tensor descriptors or tensor payloads. Model files are not uploaded, executed, or loaded into memory during import. GGUF v1 and non-GGUF formats are not supported. Importing/cataloging a model does not mean it is ready to run; actual weight loading, tokenizer/runtime integration, and text generation are planned for 0.6.0.

## Technology

- Tauri 2, Rust, HTML/CSS/JavaScript
- sysinfo 0.33.1 for cross-platform system inventory and memory readings
- serde and serde_json for Tauri command serialization and local metadata

## Prerequisites

Install stable Rust, Node.js 22 or newer, npm, and the platform-specific Tauri prerequisites described in the official [Tauri prerequisites guide](https://tauri.app/start/prerequisites/).

On Windows, install the Microsoft C++ Build Tools and WebView2 runtime as required by Tauri. On Ubuntu/Linux, install the WebKitGTK and GTK development packages required by Tauri. The CI workflow installs its Linux packages explicitly; other distributions may use different package names.

## Run

Run these commands from the repository root on Windows PowerShell, Linux, or macOS:

```sh
npm install
npm run dev
```

The dev script generates platform icons from the maintained SVG source before starting Tauri.

## Build

```sh
npm install
npm run build
```

To regenerate icons independently, run `npm run icons`. Generated platform icon files are build artifacts; `src-tauri/icons/sia.svg` is the maintained source. A direct `cargo build` bypasses the icon-generation script and may fail if generated icon files are absent.

## Local storage and settings

Sia stores settings and user data beneath the OS-specific Tauri application-data directory, not beside the executable. Settings use a versioned JSON schema and are saved when the resource profile changes. Before replacing settings, Sia preserves a `settings.json.bak` copy. If settings are invalid, Sia attempts backup recovery; otherwise it uses safe defaults while preserving the original file and displaying a warning.

Storage folders are initialized for settings, models, datasets, conversations, checkpoints, logs, and backups. Imported GGUF model files are copied into the local models folder; model metadata is stored in `models/registry.json` using schema version 1. Cloud synchronization and destructive cleanup are not implemented. Back up the app-data directory to preserve settings and imported models.

## Resource manager

Open **Settings** to choose a resource profile and refresh current system memory information. Efficiency, Balanced, and Performance adjust planning targets and suggested CPU thread counts; they do not impose operating-system limits. The workload estimator accepts a model file size and provides rough inference or training memory estimates against a conservative budget. It is an early preflight aid only and does not start a workload.

Resource estimates are advisory approximations. They do not guarantee that a model fits. Actual usage depends on model architecture, quantization, context length, batch size, optimizer, runtime, and other applications. GPU capability remains unknown because GPU inspection is not implemented.

## Validation status

The 0.5.0 branch's GitHub Actions run **49626275945** is the required validation path for Rust formatting, unit tests, Cargo check, icon generation, and frontend syntax. At the time of this documentation update, the run is still in progress; no passing result is claimed. The CI workflow does not create a packaged desktop installer or exercise interactive runtime behavior. No local Rust test/build result is claimed.

## Documentation

- [Architecture and Feature Guide](docs/architecture-and-feature-guide.md)
- [Changelog](docs/CHANGELOG.md)
- [0.2.0 hardware detection update dump](docs/update-dumps/v0.2.0-hardware-detection.md)
- [0.3.0 adaptive resource management update dump](docs/update-dumps/v0.3.0-adaptive-resource-management.md)
- [0.4.0 local storage and settings update dump](docs/update-dumps/v0.4.0-local-storage-and-settings.md)
- [0.5.0 initial model engine update dump](docs/update-dumps/v0.5.0-initial-model-engine.md)

The public GitHub repository is the source of truth. Client updates will use verified, versioned GitHub Releases—not arbitrary code from the moving main branch.

No license has been selected yet. Public visibility does not itself grant reuse rights.
