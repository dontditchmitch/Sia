# Sia — Architecture and Feature Guide

**Status:** Living document | **Last updated:** 2026-12-15

This guide distinguishes implemented behavior from planned features. Update it whenever implementation changes.

## Purpose and principles
Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models. It should adapt to the host computer, keep workflows beginner-friendly, and never imply an unimplemented capability is available.

## Current architecture
- **Tauri 2:** native desktop window and IPC bridge.
- **Rust:** host inspection and resource estimate services.
- **Frontend:** static HTML, CSS, and JavaScript.
- **System inventory:** `src-tauri/src/system.rs`.
- **Resource planning:** `src-tauri/src/resource.rs`.
- **Local settings/storage:** `src-tauri/src/storage.rs`.
- **Entry point/command registration:** `src-tauri/src/main.rs`.
- **Continuous checks:** `.github/workflows/ci.yml`.

## Current navigation
Chat, Training, and Models remain placeholders. Settings provides resource profile selection, point-in-time resource status, workload preflight estimates, persisted preferences, and a local storage directory overview.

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

The estimate is compared with the current profile's conservative memory budget. These multipliers are intentionally disclosed approximations. They cannot account for model architecture, parameter format/quantization, tokenizer/runtime overhead, context length/KV cache, batch size, sequence length, optimizer choice, activations, fragmentation, or other applications with precision. A result marked within budget is not a guarantee. An over-budget result is a warning, not a hard block. No model workload is started by the estimator.

### Resource refresh behavior
Resource status is refreshed on user request and when the profile changes. There is no background polling, dynamic adjustment, OS-level throttling, or automatic pause. The selected profile is persisted locally by the 0.4.0 settings service.

## Dependencies and commands
- `sysinfo = "0.33.1"` for host inventory and memory readings.
- `serde` for serializable Tauri command payloads; `serde_json` for versioned settings files.
- Tauri 2 for desktop and IPC.

Commands:
- `inspect_system`: point-in-time host inventory.
- `inspect_resources(profile)`: current memory budget and CPU planning guidance.
- `estimate_workload(profile, workload, model_size_gb)`: advisory memory estimate.

## Local storage and settings (0.4.0)
Tauri resolves the platform-specific application-data directory through its path API. `storage.rs` initializes separate `settings`, `models`, `datasets`, `conversations`, `checkpoints`, `logs`, and `backups` directories. The settings document is JSON with schema version 1 and a validated resource-profile value. The selected profile loads on startup and is saved when changed.

Settings writes use a temporary file, flush it, preserve the previous settings as `settings.json.bak`, and then replace the active file. Invalid settings trigger a backup-recovery attempt; if that fails, safe defaults are returned with a warning and the original file is left untouched. The storage panel displays paths and recovery warnings. No file deletion, cleanup, cloud sync, or model/dataset/conversation persistence is implemented yet.

Tauri commands: `get_app_settings`, `save_app_settings(settings)`, and `inspect_storage`.

## Chat and inference — planned
Chat will load a compatible model, tokenize context, generate output, allow stopping generation, and save conversations locally. Chat must not silently train or alter weights.

## Training and datasets — planned
Sia is intended to support training from scratch and fine-tuning compatible models. Dataset import must preserve originals, preview and validate records, and produce separate prepared data. Training should report progress/metrics and preserve recoverable checkpoints. Small datasets and low-end hardware impose real limits; training loss is not conversational quality.

## Tokenizer and model runtime — planned
Tokenizer/model compatibility must be validated. CPU is the baseline; GPU acceleration will be offered only when an installed runtime supports the detected device.

## Models, checkpoints, and data content — planned
The 0.4.0 storage folders are foundations only. Model metadata, import/export, checkpoint management, and actual dataset/conversation/log persistence remain future work. User data should not live in the installation directory.

## First launch, diagnostics, and recovery — planned
First launch should scan hardware, create local data directories, choose safe defaults, and explain limitations. Diagnostics should avoid private content; recovery must not silently delete user data.

## Release updater — planned
Use versioned GitHub Releases, verified metadata/packages, signing, backup, user approval, and rollback. Do not execute arbitrary code from the moving main branch.

## Documentation lifecycle
Every update must modify this guide, `docs/CHANGELOG.md`, and a versioned technical dump. README/build instructions must match implementation. Record actual test/build outcomes; never label unrun checks as passing.
