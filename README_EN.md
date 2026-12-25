<div align="center">

# RPG Maker Asset Studio

**A desktop tool for decrypting and encrypting RPG Maker MV / MZ assets**

Tauri 2 · Rust · React · TypeScript

[English](README_EN.md) | [简体中文](README_ZH.md)

</div>

> Single-file EXE · Offline · Simplified Chinese / English · Windows desktop

## What is this

A desktop tool for RPG Maker MV / MZ that **decrypts and encrypts** PNG, OGG, and M4A game assets. Decrypting a PNG doesn't even need a key — the encrypted header is simply swapped back for the standard PNG header.

- One exe and you're set: no installer, no Node.js, no internet.
- Everything runs locally; game assets and keys never leave your machine.
- For lawful uses only (learning, backups, localization, porting, asset migration). Respect game licenses and the law; don't redistribute assets you don't own.

Technically, this project was rewritten by its author (外号网管 / nicknameadm) with **Tauri 2 + Rust + React + TypeScript**: Rust handles file I/O, format conversion, key detection, and queue scheduling; React renders the UI. The algorithms come from the author's earlier [RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS) project — see [origins and credits](#project-origins-and-acknowledgements).

## Screenshots

![Main window](docs/images/main-window.png)

![Multiple queues](docs/images/queue-management.png)

## Features

### Decrypt and encrypt

| Mode | Input | Output | Notes |
| --- | --- | --- | --- |
| **Decrypt** | `.rpgmvp` / `.png_`, `.rpgmvo` / `.ogg_`, `.rpgmvm` / `.m4a_` | Standard `.png` / `.ogg` / `.m4a` | Only encrypted files by default (plain files can be stream-copied optionally). Leave the key empty to restore a PNG header without a key; audio needs a key |
| **Encrypt** | `.png`, `.ogg`, `.m4a` | MV: `.rpgmvp` / `.rpgmvo` / `.rpgmvm`<br>MZ: `.png_` / `.ogg_` / `.m4a_` | Needs a key; target engine MV or MZ |

- The old "Restore" mode is merged into Decrypt: decrypt a PNG with an empty key and the first 32 bytes of the encrypted header are replaced with the standard PNG header — no key needed. Audio still requires a key.
- No previews are generated during processing; results go straight into the destination folder or ZIP, which keeps things fast and memory-light.

### Key detection

The key is the hex string in the game's `System.json` (`encryptionKey` field, at least 32 hex characters). You can:

- paste it yourself;
- click **Detect System.json** and pick the file;
- or leave it empty and just add files — in Decrypt mode the app searches for `System.json` around the game folder (up to 5 levels up or down), then tries to derive the key from an encrypted PNG header.

Without a key: plain files are still copied, encrypted files fail individually with a hint. Fill in the key and hit **Retry failed**. Encrypt mode requires a key up front and never searches for one.

### Multiple queues

- Each selected folder becomes its own queue; files selected together form one "Selected files" queue.
- Each queue can start, pause, resume, cancel, remove, and retry failed items; **Start sequentially** runs every queue in one go.
- A queue freezes its file list and settings when it starts — later changes don't affect running queues.
- Pausing finishes writing the current file safely, and resuming never reprocesses completed files.
- Cancelling a folder queue deletes the files it has written (unrelated files in the output folder are untouched) and resets every task to pending; restarting processes everything from scratch. A ZIP queue is one unit — cancelling discards the temp archive, and retrying rebuilds the whole ZIP.

### Output and reliability

- Two output modes: **Folder** (keeps directory structure) and **ZIP** (written incrementally, finalized only when everything succeeds).
- Files are written as `.incomplete` temp files and renamed on success — a failure never leaves half a file behind.
- Streaming I/O with bounded buffers: no asset is ever loaded into memory whole.
- Input files are read-only, and one failed file never blocks the rest.

## Quick start

1. Pick a mode: **Decrypt** or **Encrypt** (PNG decryption works without a key).
2. Enter the key, click **Detect System.json**, or leave it empty and let the app find it.
3. Choose **Folder** or **ZIP** output; for encryption also pick the engine, **MV** or **MZ**.
4. Click **Add folder** / **Add files**, or drag a game folder into the window.
5. Hit **Start** in the queue pane; use **Start sequentially** for multiple queues.
6. Pause, resume, or cancel anytime; for failures, expand **Error details**, fix the key, and click **Retry failed**.

## Project origins and acknowledgements

The UI and architecture are original designs of this repository; the decrypt/encrypt algorithms stand on these community projects:

```text
Petschko/RPG-Maker-MV-Decrypter (2016, original project)
        │
        ▼
linfen0/RPG-Maker-MV-Decrypter-Remaster (community enhanced edition)
        │
        ▼
nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS (author's NeutralinoJS desktop project, discontinued)
        │
        ▼
RPG Maker Asset Studio (this project, rewritten with React + Tauri 2)
```

- **[Petschko/RPG-Maker-MV-Decrypter](https://github.com/Petschko/RPG-Maker-MV-Decrypter)**: created by Peter Dragicevic in 2016 — the starting point of all algorithms here.
- **[linfen0/RPG-Maker-MV-Decrypter-Remaster](https://github.com/linfen0/RPG-Maker-MV-Decrypter-Remaster)**: the community enhanced edition.
- **[RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS)**: the author's own previous project, discontinued due to NeutralinoJS performance limits — the direct predecessor of this app.
- Also thanks to the maintainers of **Tauri, Rust, React, TypeScript, Vite** and `tauri-plugin-dialog`, `zip-rs`, `walkdir`, `serde`, `hex`, `tempfile`, and other open-source projects.

This is an independent community derivative, not an official release by Petschko or linfen0; upstream algorithm work is not claimed as original here. All sources and dependencies remain under their own licenses.

## Building

The release target is a **single-file Windows EXE** for Windows 10/11 x64. Building requires:

| Dependency | Requirement |
| --- | --- |
| [Node.js](https://nodejs.org/) | 22 LTS or newer (Vite 8 requires 20.19+ or 22.12+) |
| [Rust](https://www.rust-lang.org/tools/install) | 1.85 or newer (Edition 2024) |
| C++ build tools | Visual Studio Build Tools: "Desktop development with C++" + Windows SDK |
| [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) | Needed to run the app; usually preinstalled on Win10/11 |

The first dependency install and first Rust build need internet; the built exe needs nothing.

Daily operations are the five launchers in the repository root — just double-click:

| Launcher | What it does |
| --- | --- |
| `安装依赖.bat` | Checks the Node.js / Rust toolchain, then runs `npm ci` + `cargo fetch` |
| `调试.bat` | Opens the Tauri desktop window for debugging, with frontend hot reload |
| `测试.bat` | Runs Node boundary tests + Rust unit tests |
| `构建.bat` | Auto-installs missing dependencies, then tests and builds the single-file EXE |
| `清理.bat` | Removes all regenerable outputs (`node_modules`, `dist`, `target`, …) |

If you prefer the command line, the corresponding scripts are `scripts/install.ps1`, `debug.ps1`, `test.ps1`, `build.ps1`, and `cleanup.ps1`; for debugging you can also run `npm run dev:desktop` (`npm run dev` starts the frontend only — file dialogs and queues don't work in a plain browser).

The build output is:

```text
src-tauri/target/release/RPG Maker Asset Studio.exe
```

It's a single portable file, but the target machine needs WebView2 Runtime. The Tauri bundler is disabled (`bundle.active = false`), so no installer is produced. The first build compiles all Rust dependencies and is slow; later builds are incremental.

> Optional tests: an external-game fixture check (set `$env:RPG_TEST_GAME`, `$env:RPG_TEST_UNPACKED`, `$env:RPG_TEST_KEY`, then run `npm run test:rust:fixture`) and a ZIP benchmark (`$env:RPG_BENCH_INPUT`, `$env:RPG_BENCH_KEY`, then run `npm run bench:zip`). Regular tests need no game samples.

## Project structure

```text
RPG Maker Asset Studio/
├─ *.bat / scripts/           Five thin launchers and their PowerShell scripts
├─ src/                       React + TypeScript frontend
│  ├─ App.tsx                 Page composition
│  ├─ api.ts                  Tauri command / event wrappers
│  ├─ components/ hooks/ lib/ UI components, state hooks, dialogs, progress
│  └─ styles/                 Styles
├─ src-tauri/                 Tauri 2 / Rust backend
│  ├─ src/commands.rs         Tauri commands and progress events
│  ├─ src/engine.rs           Queue state transitions
│  ├─ src/scheduler.rs        Threads and global scheduling
│  ├─ src/worker.rs           Queue execution, cancellation, ZIP rollback
│  ├─ src/sources.rs          Path scanning and automatic key discovery
│  ├─ src/processing/         Format, key, codec, storage pipeline
│  └─ tauri.conf.json         Window, CSP, and build configuration
├─ tests/business.test.mjs    Frontend/backend boundary test
└─ docs/                      Release notes, architecture and queue rules (Chinese)
```

Architecture in one sentence: the frontend only renders snapshots and sends commands; queue state and scheduling live entirely in the Rust backend.

```mermaid
flowchart LR
    UI["React UI"] -->|"Tauri invoke"| CMD["Rust commands"]
    CMD --> ENGINE["Queue state engine.rs"]
    CMD --> SCHED["Global scheduling scheduler.rs"]
    SCHED --> WORKER["Queue execution worker.rs"]
    WORKER --> PROC["File pipeline processing/"]
    PROC --> OUT[("Output folder / ZIP")]
    WORKER -->|"queue-progress event"| UI
```

More details in [Architecture and queue rules](docs/架构与队列规则.md) and [Release notes](docs/发布说明.md) (both in Chinese).

## Contributing

Issues and PRs are welcome. When reporting a problem, please include: OS and app version, RPG Maker version (MV/MZ), mode and output type, reproduction steps, and error details. Redact keys and game files, and never upload copyrighted game assets.

If you find this project useful, consider giving it a star.

## License

This project continues the upstream **MIT** license — see [LICENSE](LICENSE). The original tool is copyright (c) 2016 Peter Dragicevic; retain the copyright and license notices when redistributing. This project grants no rights to any game assets.
