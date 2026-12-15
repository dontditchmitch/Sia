# Sia — Architecture and Feature Guide

**Status:** Living document | **Last updated:** 2026-12-15

This guide describes implemented behavior separately from planned features. Update it whenever implementation changes.

## Purpose and principles
Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models. It should adapt to the host computer, keep workflows beginner-friendly, and never imply an unimplemented capability is available.

## Current architecture
- **Tauri 2:** native desktop window and IPC bridge.
- **Rust:** host inspection and future resource/model/training/storage services.
- **Frontend:** static HTML, CSS, and JavaScript.
- **System inventory:** `src-tauri/src/system.rs`.
- **Entry point/command registration:** `src-tauri/src/main.rs`.
- **Continuous checks:** `.github/workflows/ci.yml`.

## Current navigation
Chat, Training, and Models are placeholders. Settings provides an on-demand system scan. The scan is not automatic or continuous.

## System detection — implemented foundation (0.2.0)
1. User opens Settings and selects **Scan this computer**.
2. Frontend invokes Tauri command `inspect_system`.
3. Rust uses `sysinfo` to refresh host information.
4. Snapshot is serialized through `serde` and returned to the frontend.
5. UI renders the result as text.

Detected inventory:
- OS name/version and kernel version when available.
- CPU brand/vendor, architecture, logical processors, physical core count when available.
- Runtime CPU feature flags: SSE2, AVX, AVX2, AVX-512F on x86/x86_64; NEON on aarch64. Unsupported values remain unknown.
- Total, available, and used system memory.
- Storage volumes, mount points, total and available bytes.

These are point-in-time values, not a guarantee of memory available to a model or proof that a workload will fit.

### GPU limitation
GPU enumeration is not implemented. The UI says **Not inspected in this release**. This is not evidence that the host lacks a GPU. Detecting a GPU later will also not prove a supported inference/training backend can use it.

### Dependencies
- `sysinfo = "0.33.1"` for system inventory.
- `serde` for command serialization.
- Tauri 2 for the frontend/backend bridge.

## CI workflow
The GitHub Actions workflow runs Rust formatting, Rust tests, and Cargo checks on Ubuntu and Windows, plus a JavaScript syntax check. CI results must be inspected before claiming a successful build.

## Adaptive resource manager — planned
Future resource management will estimate workload needs, apply conservative limits, and monitor pressure. Efficiency, Balanced, and Performance profiles are planned. Estimates must include model/runtime, optimizer, activations, application overhead, and safety margin—not merely installed RAM/VRAM.

## Chat and inference — planned
Chat will load a compatible model, tokenize context, generate output, allow stopping generation, and save conversations locally. Chat must not silently train or alter weights.

## Training and datasets — planned
Sia is intended to support training from scratch and fine-tuning compatible models. Dataset import must preserve originals, preview and validate records, and produce separate prepared data. Training should report progress/metrics and preserve recoverable checkpoints. Small datasets and low-end hardware impose real limits; training loss is not conversational quality.

## Tokenizer and model runtime — planned
Tokenizer/model compatibility must be validated. CPU is the baseline; GPU acceleration will be offered only when an installed runtime supports the detected device.

## Models, checkpoints, and local storage — planned
Model metadata, import/export, checkpoint management, and OS-appropriate application-data storage are future work. User data should not live in the installation directory.

## First launch, diagnostics, and recovery — planned
First launch should scan hardware, create local data directories, choose safe defaults, and explain limitations. Diagnostics should avoid private content; recovery must not silently delete user data.

## Release updater — planned
Use versioned GitHub Releases, verified metadata/packages, signing, backup, user approval, and rollback. Do not execute arbitrary code from the moving main branch.

## Documentation lifecycle
Every update must modify this guide, `docs/CHANGELOG.md`, and a versioned technical dump. README/build instructions must match implementation. Record actual test/build outcomes; never label unrun checks as passing.
