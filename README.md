# Sia

**Sia** is a lightweight, local-first desktop application for creating, training, managing, and chatting with small language models.

The project is being built from the ground up. Its guiding principle is:

> The software should adapt to the computer, rather than expecting the user to adapt the computer to the software.

## Project principles

- Lightweight desktop footprint and minimal background activity.
- Hardware-aware defaults and safe resource limits.
- Beginner-friendly chat, dataset, and training workflows.
- Local-first storage for models, datasets, checkpoints, and conversations.
- Modular Rust core with a Tauri desktop interface.
- Clear documentation, changelogs, and technical update dumps for every update.

## Current status

**Version:** 0.1.0 (foundation)

This initial foundation establishes the desktop shell and project documentation. Hardware detection, resource management, model execution, chat, and training are planned features and are not yet implemented.

## Planned navigation

- **Chat** — interact with a loaded model.
- **Training** — import, prepare, and use datasets to train models.
- **Models** — create, import, and manage models and checkpoints.
- **Settings** — configure performance and application behavior.

Unavailable capabilities will be clearly identified in the interface until implemented.

## Technology

- [Tauri 2](https://tauri.app/) for the desktop shell.
- Rust for the application core and, as the project grows, model and training workloads.
- A lightweight web frontend for the interface.

## Development prerequisites

Install a current stable Rust toolchain, Node.js with npm, and the platform-specific Tauri prerequisites. See the [Tauri prerequisites guide](https://tauri.app/start/prerequisites/).

## Run in development

```bash
npm install
npm run tauri dev
```

## Build

```bash
npm run tauri build
```

The first build may download dependencies. Build and runtime verification must be performed on a machine with the required platform toolchain.

## Documentation

- [Architecture and Feature Guide](docs/architecture-and-feature-guide.md)
- [Changelog](docs/CHANGELOG.md)
- [Update dumps](docs/update-dumps/)

## Updates

The public repository is the project's source of truth. Client updates are planned to use versioned GitHub Releases and verified release metadata/packages—not arbitrary code from the moving `main` branch. The updater is not part of this foundation milestone.

## License

No license has been selected yet. Until one is added, the repository's public visibility does not itself grant permission to reuse, modify, or redistribute its contents.
