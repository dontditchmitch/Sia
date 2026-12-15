# Sia — Architecture and Feature Guide

**Status:** Living document | **Last updated:** 2026-12-15

This guide distinguishes implemented behavior from planned features. Update it whenever implementation changes.

## Purpose and principles

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models. It should adapt to the host computer, keep workflows beginner-friendly, and never imply an unimplemented capability is available.

## Current architecture

- **Tauri 2:** native desktop window and IPC bridge.
- **Rust:** host inspection, resource estimates, settings persistence, and model-library services.
- **Frontend:** static HTML, CSS, and JavaScript.
- **System inventory:** `src-tauri/src/system.rs`.
- **Resource planning:** `src-tauri/src/resource.rs`.
- **Local settings/storage:** `src-tauri/src/storage.rs`.
- **GGUF model library:** `src-tauri/src/model.rs`.
- **Entry point/command registration:** `src-tauri/src/main.rs`.
- **Continuous checks:** `.github/workflows/ci.yml`.

## Current navigation and implemented scope

- **Chat:** introductory screen only; no model loading, prompt submission, or generation.
- **Training:** planned workspace; no training jobs or dataset preparation.
- **Models:** local GGUF import, bounded metadata validation, and registry listing.
- **Settings:** resource profile selection, point-in-time resource status, workload preflight estimates, persisted preferences, and local storage directory overview.

## System detection (0.2.0)

The user requests a scan; frontend invokes `inspect_system`; Rust uses `sysinfo` and serializes the snapshot. Inventory includes OS/kernel, CPU identifiers and core counts, runtime CPU features, memory, and disk volumes. GPU enumeration is not implemented; unknown GPU state must not be presented as hardware absence.

## Adaptive resource planning (0.3.0)

### Profiles

The frontend offers:
- **Efficiency:** 60% installed-memory planning target; 50% CPU planning target.
- **Balanced:** 70% memory; 75% CPU.
- **Performance:** 80% memory; 100% CPU.

The profile's memory budget is the lower of its installed-memory fraction and 75% of currently available memory. Suggested CPU threads are derived from the logical processor count and profile fraction, with at least one thread. These are planning targets only; they are not enforced by the operating system. The app does not terminate other processes.

### Recommendation

A simple hardware heuristic recommends Efficiency below 8 GiB RAM or at two or fewer logical processors; Performance at 24 GiB or more and at least eight logical processors; otherwise Balanced. This is a starting recommendation, not a benchmark or proof of workload suitability.

### Workload preflight estimator

The user enters model file size in GB and chooses inference or training. Current coarse assumptions:
- Inference: 1.35 × model file size + 0.5 GiB.
- Training/fine-tuning: 4.5 × model file size + 1 GiB.

The estimate is compared with the current profile's conservative memory budget. These multipliers are disclosed approximations. They cannot account for model architecture, parameter format/quantization, tokenizer/runtime overhead, context length/KV cache, batch size, sequence length, optimizer choice, activations, fragmentation, or other applications with precision. A result marked within budget is not a guarantee. An over-budget result is a warning, not a hard block. No model workload is started by the estimator.

### Resource refresh behavior

Resource status is refreshed on user request and when the profile changes. There is no background polling, dynamic adjustment, OS-level throttling, or automatic pause. The selected profile is persisted locally by the 0.4.0 settings service.

## Local storage and settings (0.4.0)

Tauri resolves the platform-specific application-data directory through its path API. `storage.rs` initializes separate `settings`, `models`, `datasets`, `conversations`, `checkpoints`, `logs`, and `backups` directories. The settings document is JSON with schema version 1 and a validated resource-profile value. The selected profile loads on startup and is saved when changed.

Settings writes use a temporary file, flush it, preserve the previous settings as `settings.json.bak`, and then replace the active file. Invalid settings trigger a backup-recovery attempt; if that fails, safe defaults are returned with a warning and the original file is left untouched. The storage panel displays paths and recovery warnings. No file deletion, cleanup, cloud sync, or general schema migration framework is implemented.

Tauri commands: `get_app_settings`, `save_app_settings(settings)`, and `inspect_storage`.

## GGUF model library (0.5.0)

### Supported import format and parser boundary

The initial model library accepts local files with the `.gguf` extension and GGUF format versions 2 and 3. The Rust service validates:
- The `GGUF` magic header and supported version.
- A non-zero tensor count within a conservative parser safety limit.
- A bounded metadata-entry count and bounded UTF-8 metadata strings.
- Supported metadata value types while safely skipping unneeded values and arrays.
- A maximum recursive metadata-array nesting depth of 32.
- A non-empty `general.architecture` metadata field.

The parser reads `general.name`, `general.architecture`, `general.file_type`, and `general.parameter_count` when present and encoded in the expected supported value types. Unknown metadata is skipped rather than interpreted as executable content. Malformed/truncated metadata, unsupported versions, invalid UTF-8 strings, excessive arrays/nesting, and unexpected value types are rejected.

**Integrity boundary:** this implementation parses the GGUF header and metadata section only. It does not parse or verify tensor descriptors, tensor offsets, tensor payloads, or the complete file's internal consistency. A successful import is not proof that a future inference runtime can load the model.

### Import and registry flow

The user supplies the full path to a local GGUF file in the Models view. The backend canonicalizes the source path, checks that it is a regular file with a GGUF extension, validates the header/metadata, then copies the source into the app-data models directory. The original file is not modified. The registry is stored at `models/registry.json` using schema version 1.

Each registry record includes a generated ID, display name, architecture, optional GGUF file type and parameter count, file size, copied model path, and import timestamp. The UI renders these fields using text nodes rather than interpreting model metadata as HTML. Model contents are not uploaded, executed, or loaded into memory during import.

Tauri commands:
- `list_models`: read the local registry.
- `import_model(source_path, display_name)`: validate and copy a local GGUF file, then add its metadata to the registry.

### Boundaries and recovery

This milestone is a model-library/import engine, not an inference runtime. It does not load weights, tokenize prompts, generate text, download models, support GGUF v1 or non-GGUF formats, remove models, verify model provenance/signatures, or support concurrent registry writers. Registry persistence uses a temporary file and backup when replacing an existing registry, but registry recovery is not yet exposed as a user workflow. Imported model files are user data; preserve the app-data models directory when backing up or moving Sia.

## Chat and inference — planned (0.6.0)

Chat will load a compatible model through a CPU-first inference backend, tokenize context, generate output, allow stopping generation, and save conversations locally. Chat must not silently train or alter weights. Runtime integration must be evaluated for native build requirements, Windows/Linux compatibility, memory mapping, context/KV cache, and low-memory devices before dependency selection.

## Training and datasets — planned

Sia is intended to support training from scratch and fine-tuning compatible models. Dataset import must preserve originals, preview and validate records, and produce separate prepared data. Training should report progress/metrics and preserve recoverable checkpoints. Small datasets and low-end hardware impose real limits; training loss is not conversational quality.

## Tokenizer and model runtime — planned

Tokenizer/model compatibility must be validated. CPU is the baseline; GPU acceleration will be offered only when an installed runtime supports the detected device. GGUF metadata parsing does not itself establish that a model is loadable by a future runtime.

## Models, checkpoints, and data content — planned

The 0.4.0 storage folders and 0.5.0 GGUF registry are foundations. Checkpoint management, dataset/conversation/log persistence, model removal/backup UX, and import provenance checks remain future work. User data should not live in the installation directory.

## First launch, diagnostics, and recovery — planned

First launch should scan hardware, create local data directories, choose safe defaults, and explain limitations. Diagnostics should avoid private content; recovery must not silently delete user data.

## Release updater — planned

Use versioned GitHub Releases, verified metadata/packages, signing, backup, user approval, and rollback. Do not execute arbitrary code from the moving main branch.

## Build and CI workflow

The supported project scripts are `npm run dev` and `npm run build`; both generate platform icons before invoking Tauri. CI runs on Windows and Ubuntu, installs Node.js 22 and stable Rust with rustfmt, generates icons, runs `cargo fmt --check`, `cargo test`, and `cargo check`, and separately runs `node --check src/main.js`. CI does not currently package the desktop app or perform interactive smoke tests. Linux CI installs the Tauri/WebKitGTK system development packages listed in `.github/workflows/ci.yml`; follow the Tauri prerequisite guide for local platform-specific setup.

## Documentation lifecycle

Every update must modify this guide, `docs/CHANGELOG.md`, and a versioned technical dump. README/build instructions must match implementation. Record actual test/build outcomes; never label unrun checks as passing.
