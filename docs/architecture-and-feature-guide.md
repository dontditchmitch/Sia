# Sia — Architecture and Feature Guide

**Status:** Living design document  
**Last updated:** 2026-12-15  
**Purpose:** Explain what each part of Sia does, how it works, and how the parts fit together.

> This document must be updated whenever a feature is added, changed, or removed. It describes the current implementation and planned design separately. Planned features must not be represented as completed functionality.

## 1. Project purpose and principles

Sia is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

Its guiding principle is: **the software should adapt to the computer, rather than expecting the user to adapt the computer to the software.**

Core principles:
- Keep the installed application and background activity small.
- Inspect hardware and choose safe defaults before starting expensive work.
- Keep common workflows understandable to beginners.
- Store models, datasets, checkpoints, settings, and conversations locally by default.
- Separate interface, system services, model runtime, training, and storage.
- Preserve user data and recover from interrupted operations.
- Document every update with a changelog and a detailed update dump.

## 2. Current application structure

### Desktop shell — Tauri 2

Tauri creates the native desktop window and hosts the web-based interface. It is responsible for presenting screens and forwarding application requests to Rust commands. The current shell uses static HTML, CSS, and JavaScript; no frontend framework is required at this stage.

### Core — Rust

Rust is the application backend. The initial entry point creates the Tauri application. Future Rust modules will own hardware detection, resource planning, dataset processing, tokenization, model execution, training, and storage.

### Current repository layout

```text
Sia/
├── src/                         # HTML, CSS, and JavaScript interface
├── src-tauri/
│   ├── src/main.rs              # Rust/Tauri entry point
│   ├── Cargo.toml               # Rust dependencies
│   ├── build.rs                 # Tauri build integration
│   └── tauri.conf.json          # Desktop app configuration
├── docs/
│   ├── architecture-and-feature-guide.md
│   ├── CHANGELOG.md
│   └── update-dumps/
├── package.json
├── README.md
└── .gitignore
```

## 3. Interface and navigation

The interface currently provides four navigation areas:
- **Chat:** currently displays that no model engine is available yet.
- **Training:** explains that dataset and training workflows are planned.
- **Models:** explains that model management is planned.
- **Settings:** shows the intended local-first behavior and planned automatic performance profile.

The current navigation is simple client-side view switching. It does not load models, start training, or persist user settings. Placeholder states are intentional: they prevent the interface from implying that unfinished features work.

## 4. System detection — planned

System detection will inspect:
- Operating system and CPU architecture.
- CPU model and logical processor count.
- Available system memory and memory pressure where supported.
- GPU model, usable compute backend, and available graphics memory where supported.
- Available disk space.
- Relevant CPU instruction sets and acceleration support.

The Rust system module should use platform-supported interfaces. If a value cannot be reliably obtained, it must be marked unknown rather than guessed. Detecting a GPU is not sufficient to claim that Sia can use it; the selected runtime must support that device.

## 5. Adaptive resource manager — planned

The resource manager will estimate task requirements, apply safe resource limits, and monitor pressure while work is running.

Proposed profiles:
- **Efficiency:** prioritize lower memory use and reduced CPU activity.
- **Balanced:** use moderate limits and adapt to system pressure.
- **Performance:** use more available resources while retaining safety limits.

Before starting a task, Sia should estimate whether it is practical. During execution it should respond to memory pressure by reducing workload, pausing safely, or asking the user to intervene. Estimates must account for application overhead and model/runtime needs—not just installed RAM or VRAM.

## 6. Chat and inference — planned

Chat will be separate from training. Normal conversations must not silently alter model weights.

Expected flow:
1. User selects a compatible model.
2. Inference engine loads it after a resource check.
3. Tokenizer converts conversation context to token IDs.
4. Model generates output tokens.
5. Tokenizer decodes them into readable text.
6. Interface displays and locally saves the conversation.

Users should be able to stop generation, revisit conversations, and adjust common generation settings. Conversation history should only become training data through an explicit, reviewable dataset workflow.

## 7. Training — planned

Sia is intended to support two distinct workflows as compatible runtimes are implemented:

- **Train from scratch:** initialize a model and learn its weights from a dataset. This is useful for experimentation but typically needs substantial suitable data and compute to achieve strong conversational behavior.
- **Fine-tune:** continue training a compatible existing model on curated examples. This may be a more practical path to conversational capability on modest hardware.

A training job should validate its model and dataset, estimate resource requirements, show a plain-language run summary, execute training, report metrics, and save checkpoints. Pause/resume should be supported only when the training backend can safely restore the required state.

Loss is a training metric, not a guarantee of conversational quality.

## 8. Dataset import and preparation — planned

The dataset workflow will:
1. Import supported files without changing the originals.
2. Detect formats and parse records.
3. Preview representative examples.
4. Report malformed, empty, duplicate, or questionable records.
5. Let the user map fields to training examples.
6. Validate compatibility with the selected training mode.
7. Save a separate prepared dataset and its preparation metadata.

Errors should be explained in plain language with suggested fixes. The original import should remain available.

## 9. Tokenizer — planned

A tokenizer converts text to token IDs and generated token IDs back to text. Each model must be paired with a compatible tokenizer and associated metadata. Sia should prevent accidental tokenizer/model mismatches.

## 10. Model runtime — planned

The model runtime will validate model metadata and format, estimate memory requirements, load supported weights, and execute forward passes. CPU execution is the baseline goal; GPU acceleration will be optional and available only where a supported backend exists.

Runtime modules should be loaded only when needed to keep idle resource usage low.

## 11. Model library and checkpoints — planned

The model library will support creating, importing, inspecting, organizing, exporting, and deleting compatible models.

Model metadata should record architecture, parameter count, tokenizer, format, origin, training history, parent model where applicable, and checkpoint references.

A resumable training checkpoint may contain more than model weights—for example optimizer and scheduler state and training step. Sia must distinguish resumable checkpoints from inference-only exports and validate files before replacing known-good data.

## 12. Local storage and privacy — planned

The storage layer will centralize paths and persistence for settings, datasets, models, checkpoints, conversations, and logs. User data should live in the operating system's application-data directory, not inside the installation folder.

Writes should use temporary files and atomic replacement where supported. Data should remain local by default. Any future network transfer of private data must be explicit and user-controlled.

## 13. First-launch setup — planned

First launch should inspect the system, create required data directories, choose conservative defaults, explain practical capabilities, and guide the user to create or import a model. Technical details should be available without making them mandatory.

## 14. Diagnostics and recovery — planned

Long-running tasks should report progress and actionable errors. Logs should avoid recording private conversation or dataset content by default.

Sia should preserve known-good model/checkpoint files, validate before replacing data, and explain which operation failed and what remains safe. Recovery should never silently delete user data.

## 15. Release and update system — planned

The public GitHub repository is the source repository. Client distribution should use versioned GitHub Releases rather than executing code from the moving default branch.

The planned updater should support release channels, platform compatibility checks, integrity verification, signed update metadata/packages, user approval settings, backups, progress reporting, and rollback. A public repository alone does not provide a safe update mechanism. Signing keys must remain private and outside the repository.

## 16. Documentation and feature lifecycle

Every update must:
1. Update this guide to describe actual behavior.
2. Add a human-readable entry to `docs/CHANGELOG.md`.
3. Add a dated, versioned technical dump under `docs/update-dumps/`.
4. Record files changed, architectural/data-flow changes, dependencies, tests and results, known issues, compatibility, and rollback considerations.
5. Keep README, setup, and troubleshooting instructions consistent.

Document what is implemented, what is planned, and what is unsupported. A feature is not complete until documentation reflects the tested implementation.
