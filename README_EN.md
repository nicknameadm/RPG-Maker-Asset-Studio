<div align="center">

# RPG Maker Asset Studio

**A desktop toolkit for decrypting, encrypting, and restoring RPG Maker MV / MZ assets**

Tauri 2 · Rust · React · TypeScript

[English](README_EN.md) | [简体中文](README_ZH.md)

</div>

> Single-file EXE · Offline · Simplified Chinese / English · Windows desktop

## Introduction

**RPG Maker Asset Studio** is a desktop tool for RPG Maker MV / MZ that **decrypts and encrypts** PNG, OGG, and M4A game assets. In Decrypt mode, an encrypted PNG can also have its standard PNG header restored without a key.

This project uses the algorithm and asset-processing capabilities of [RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS), developed by its author (外号网管 / nicknameadm), and implements the current desktop application with **Tauri 2 + Rust + React + TypeScript**. Rust handles file I/O, format conversion, key detection, and queue scheduling, while React renders the interface. Releases ship as a single executable without an installer.

- No Node.js and no network connection are required at runtime.
- All processing happens locally; game assets and keys are never uploaded.
- The project is intended for lawful uses such as learning, backups, localization, porting, and asset migration. Respect game licenses and local laws, and do not redistribute assets you do not have the rights to.

## Screenshots

**Main window and empty queue**

![RPG Maker Asset Studio main window](docs/images/main-window.png)

**Multiple queues and processing settings**

![Multiple processing queues](docs/images/queue-management.png)

## Features

### Processing modes

| Mode | Input | Output | Notes |
| --- | --- | --- | --- |
| **Decrypt** | `.rpgmvp` / `.png_`, `.rpgmvo` / `.ogg_`, `.rpgmvm` / `.m4a_` | Standard `.png` / `.ogg` / `.m4a` | Processes only encrypted assets by default; with “All files”, plain assets are copied as streams. Leaving the key empty while decrypting a PNG restores the standard PNG header without a key; audio decryption requires a key |
| **Encrypt** | `.png`, `.ogg`, `.m4a` | MV: `.rpgmvp` / `.rpgmvo` / `.rpgmvm`<br>MZ: `.png_` / `.ogg_` / `.m4a_` | Requires a key; choose target engine MV or MZ |

- The UI offers only two processing modes: **Decrypt** and **Encrypt**. The former Restore mode has been merged into Decrypt mode: when decrypting an encrypted PNG with an empty key, the first 32-byte encrypted header is replaced directly with the standard PNG header. Other encrypted assets (audio) still require a key.
- Supports both RPG Maker MV and MZ extension mappings (`.rpgmvp` / `.rpgmvo` / `.rpgmvm` and `.png_` / `.ogg_` / `.m4a_`).
- No image previews or thumbnails are generated during processing; results are written directly to the destination folder or ZIP.

### Key detection

- The key is the hexadecimal string stored in the `encryptionKey` field of `System.json`, at least 16 bytes (32 hex characters).
- Click **Detect System.json** and pick a file to read the key. The backend can also derive the key from the first 32 bytes (encrypted header) of a PNG asset.
- In **Decrypt** mode, when the key field is left empty while adding a folder or file, the app automatically tries to:
  - find `data/System.json`, `www/data/System.json`, or `System.json` in the game folder, in subfolders up to 5 levels deep, and in up to 5 parent folders;
  - derive the key from an encrypted PNG header found in a folder or file.
- When no key is found, plain assets are still copied as-is, while encrypted assets fail individually with a hint to detect or enter a key. After providing a key, use **Retry failed**.
- **Encrypt** mode requires a key and never auto-discovers `System.json`.

### Queues and global scheduling

- Each selected folder becomes its own queue. Multiple individual files selected together form one “Selected files” queue.
- A queue freezes its file list, mode, key, target engine, output mode, and destination when it starts; queues added during a run wait for the next round.
- Each queue supports Start, Pause, Resume, Cancel, Remove, and Retry failed. The queue pane also offers **Start sequentially**, **Pause all**, **Resume all**, and **Clear all**.
- Pausing prevents further files from being dispatched and takes effect once the current file has been safely written. Resuming starts from the first pending file and never reprocesses successful files.
- **Start sequentially** snapshots the queues that are Ready or Cancelled at that moment and runs them in list order, one at a time. Queues added while it is running wait for the next round.
- Folder queues keep successfully written files when cancelled, and retrying only requeues failed items. ZIP queues are single archives: cancelling or failing discards the archive, and restarting or retrying rebuilds the complete ZIP.
- Retry failed uses the key currently entered in the UI.
- **Clear all** removes every queue in the list, including running, paused, and completed ones, and stops any remaining files. Unfinished temporary ZIP archives are discarded; in folder mode the current file may already have been written.

### Output and reliability

- Choose **Folder** or **ZIP** output; the destination is selected when a queue starts.
- Folder output preserves the selected root folder name and its nested structure. Single-file queues are written directly into the destination folder.
- **Start sequentially** asks for one output folder: folder queues write into it, and ZIP queues create `<queue-name>.zip` inside it.
- Files are first written to a sibling `.incomplete` temporary file, flushed from application buffers, and then renamed to their final names. Temporary files are cleaned up on failure, cancellation, or rename errors. Folder output relies on the operating system write cache instead of forcing a physical-device sync for every resource.
- Conversion uses bounded-buffer streaming, so an entire asset is never loaded into memory. ZIP archives are written incrementally and renamed to the final `.zip` only after the archive is finished and closed.
- Input files are read-only and never modified. An error marks only the current item as failed while the remaining tasks continue.

### Desktop experience

- Native Windows file/folder pickers, save dialogs, and desktop drag and drop for multiple folders or files at once.
- One-click switch between Simplified Chinese and English.
- Light and dark themes follow the operating system setting automatically.
- The page itself never scrolls: settings and processing queues sit side by side, staying in two columns without page scrolling even at the minimum window size of 760×600. Only the queue list scrolls inside its own pane.
- Primary queue actions are grouped in the top-right corner of each card, error details are collapsible, and an empty queue pane shows getting-started steps.

## Quick start

1. Choose **Decrypt** or **Encrypt**. In Decrypt mode, an encrypted PNG can have its standard header restored without a key by leaving the key empty; decrypting audio and all encryption operations require a key.
2. Enter a known key, or click **Detect System.json** and pick a file to load it automatically.
3. Choose **Folder** or **ZIP** output. In Encrypt mode, also choose the target engine: **MV** or **MZ**.
4. Click **Add folder**, **Add files**, or drag game folders / asset files directly into the window.
5. In the **Processing queues** pane on the right, click **Start** and choose a destination, or click **Start sequentially** to run multiple queues in one go.
6. While processing, you can pause, resume, or cancel. For failed items, expand **Error details**, enter or detect a new key, and click **Retry failed**.

## Project origins and acknowledgements

The current product UI, queue management, and desktop architecture are designed in this repository. Its encryption and decryption capabilities build on algorithm implementations and work from the community projects below. This lineage documents the origin of that work; it does not imply that the current product uses their interface or overall architecture:

```text
Petschko/RPG-Maker-MV-Decrypter (2016, original project)
        │
        ▼
linfen0/RPG-Maker-MV-Decrypter-Remaster (community enhanced edition)
        │
        ▼
nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS (author-developed NeutralinoJS desktop project)
        │
        ▼
RPG Maker Asset Studio (this project, rewritten with React + Tauri 2)
```

1. **[Petschko/RPG-Maker-MV-Decrypter](https://github.com/Petschko/RPG-Maker-MV-Decrypter)**  
   Created by Peter Dragicevic (Petschko) in 2016, this upstream project is the starting point of the algorithm lineage used here. We acknowledge Peter Dragicevic and its contributors for the original implementation and MIT license.

2. **[linfen0/RPG-Maker-MV-Decrypter-Remaster](https://github.com/linfen0/RPG-Maker-MV-Decrypter-Remaster)**  
   A community edition developed from the original decrypter. We acknowledge linfen0 and its contributors for their work on the tool, batch processing, and localization.

3. **[nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS)**  
   A downstream project developed from Remaster by this project's author, 外号网管 (nicknameadm). It continued the algorithm and asset-processing work and implemented a NeutralinoJS desktop application. Due to performance bottlenecks in NeutralinoJS, that project is no longer maintained; this repository is its successor. It is listed as the author's earlier work, not as a party to thank.

4. **RPG Maker Asset Studio (this project)**  
   Using the author-maintained NeutralinoJS project as a source for algorithm and asset-processing capabilities, the current desktop application is implemented with React + Tauri 2 + Rust. The file pipeline, key detection, queue state, and scheduling are handled by the Rust backend; the interface and queue interactions are designed for this project.

> This project is an independent community derivative, not an official release by Petschko or linfen0. Algorithm sources and third-party dependencies remain under their applicable licenses; upstream algorithm work is not claimed as original to this project.

We also acknowledge **Tauri, Rust, React, TypeScript, Vite**, the maintainers of `tauri-plugin-dialog`, `zip-rs`, `walkdir`, `serde`, `hex`, `tempfile`, and other open-source projects, as well as community members who report issues, share suggestions, and contribute code.

## Building

### Prerequisites

The current release target is a **single-file Windows desktop EXE**. Building on Windows 10/11 x64 requires:

| Dependency | Requirement |
| --- | --- |
| [Node.js](https://nodejs.org/) | 22 LTS or newer (Vite 8 requires Node.js 20.19+ or 22.12+) |
| npm | Installed with Node.js; the repository includes `package-lock.json`, so `npm ci` is recommended |
| [Rust](https://www.rust-lang.org/tools/install) | A stable toolchain that supports Rust Edition 2024 (1.85 or newer) |
| C++ build tools | Visual Studio Build Tools with the “Desktop development with C++” workload and the Windows SDK |
| [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) | Required to run and debug the desktop app; usually preinstalled on Windows 10/11 |

- See [Tauri Prerequisites](https://v2.tauri.app/start/prerequisites/) for the full Tauri 2 setup guide.
- The first dependency install and the first Rust build need internet access. The generated EXE needs neither Node.js, Rust, nor a network connection at runtime.

### Install dependencies

Double-click `安装依赖.bat` in the project root, or run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install.ps1
```

The script checks the Node.js / Rust toolchain, then runs `npm ci` (skipped when the required packages are already present) and `cargo fetch --locked` to prefetch Rust dependencies.

### Development

Double-click `调试.bat`, or run from the project root:

```powershell
npm run dev:desktop
```

This starts the Vite development server and opens the Tauri desktop window. The frontend calls the Rust backend through Tauri IPC; frontend changes hot-reload, and closing the window exits the debug session.

> `npm run dev` starts only the Vite frontend server (`http://127.0.0.1:5173`) without the Rust backend. File dialogs and queue commands are unavailable in a regular browser, so this mode is only useful for static UI debugging.

### Checks and tests

Double-click `测试.bat` to run both the Node boundary test and the Rust unit tests; you can also run them separately:

```powershell
# TypeScript type check + Vite frontend build
npm run build:web

# Node boundary test (tests/business.test.mjs)
npm test

# Rust unit tests
npm run test:rust
```

Routine Rust tests run the library target, which contains the business tests, and skip the desktop binary target with no tests. To verify every Cargo test target, run `npm run test:rust:all`.

Full external-game fixture checks and ZIP performance comparisons are optional and do not depend on a bundled `TestGame`. External decryption checks require an encrypted game folder, its matching unpacked folder, and that game's key. In PowerShell, set `$env:RPG_TEST_GAME`, `$env:RPG_TEST_UNPACKED`, and `$env:RPG_TEST_KEY`, then run `npm run test:rust:fixture`. For ZIP comparison, set `$env:RPG_BENCH_INPUT` and `$env:RPG_BENCH_KEY`, then run `npm run bench:zip`; it samples the smallest asset per extension and runs each method once by default. Set `$env:RPG_BENCH_FULL='1'` for a full three-run comparison. Timing and archive sizes are printed; temporary files go under `src-tauri/target/benchmark-<process id>`.

Rust tests cover format round trips, short-file encryption/decryption, plain-resource copying without a key, fake-header validation, PNG header key detection, key discovery from `System.json`, queue event serialization, retaining the selected top-level folder in folder output, and rebuilding ZIP archives after cancellation or failure.

External game fixture comparisons are opt-in and use the paths and key passed through the environment variables above; no game sample is required for routine Rust tests.

### Build the Windows single-file EXE

Double-click `构建.bat`, or run from the project root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build.ps1
```

The script calls `scripts\install.ps1` automatically when dependencies are missing, then runs `npm test` and `npm run build`. `npm run build` is the only build entry in `package.json` (equivalent to `tauri build --no-bundle`); its `beforeBuildCommand` runs `npm run build:web` (`tsc --noEmit && vite build`). The release binary is written to:

```text
src-tauri/target/release/RPG Maker Asset Studio.exe
```

- The Tauri bundler is disabled in `src-tauri/tauri.conf.json` (`bundle.active = false`), so no MSI or NSIS installer is produced.
- The EXE is a single portable file, but the target machine still needs **WebView2 Runtime** to run it.
- The first build compiles all Rust dependencies and takes noticeably longer than later incremental builds.

### Cleanup

Double-click `清理.bat`, or run from the project root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\cleanup.ps1
```

The script removes all reproducible outputs such as `node_modules/`, `dist/`, `src-tauri/target/`, `src-tauri/gen/`, `.tmp/`, and logs, leaving only the source skeleton; `安装依赖.bat` / `构建.bat` can regenerate everything afterwards.

## Project structure

```text
RPG Maker Asset Studio/
├─ 安装依赖.bat                Thin launcher: toolchain check + npm / Rust dependency install
├─ 构建.bat                    Thin launcher: tests + single-file EXE build
├─ 清理.bat                    Thin launcher: remove all reproducible outputs
├─ 调试.bat                    Thin launcher: Tauri development debugging
├─ 测试.bat                    Thin launcher: Node + Rust tests
├─ scripts/
│  ├─ common.ps1               Shared environment, toolchain, and dependency checks
│  ├─ install.ps1              npm ci + cargo fetch
│  ├─ build.ps1                Tests + Tauri single-file build + artifact verification
│  ├─ cleanup.ps1              Remove all reproducible outputs
│  ├─ debug.ps1                tauri dev entry
│  └─ test.ps1                 Node + Rust test entry
├─ src/                       React + TypeScript frontend
│  ├─ App.tsx                 Page composition, language switch, and interaction flows
│  ├─ main.tsx                React entry and stylesheet loading
│  ├─ api.ts                  Tauri command / event wrappers and types
│  ├─ config.ts               Mode, output, and target-engine configuration
│  ├─ i18n.ts                 Chinese and English UI copy
│  ├─ icons.tsx               Inline SVG icons
│  ├─ components/             Header, control panel, queue panel, queue card, etc.
│  ├─ hooks/                  useEngine, useDragDrop, useNotice, useSettings
│  ├─ lib/                    dialogs (file dialogs), progress (progress derivations)
│  └─ styles/                 tokens, base, layout, controls, buttons, queue, feedback, responsive
├─ src-tauri/                 Tauri 2 / Rust backend
│  ├─ src/
│  │  ├─ lib.rs               Tauri entry and command registration
│  │  ├─ main.rs              Desktop executable entry
│  │  ├─ commands.rs          Tauri commands and progress event dispatch
│  │  ├─ engine.rs            Queue state transitions and start-up validation
│  │  ├─ model.rs             Snapshots, events, and internal state types
│  │  ├─ scheduler.rs         Worker threads and sequential global scheduling
│  │  ├─ sources.rs           Path scanning, grouping, and automatic key discovery
│  │  ├─ worker.rs            Queue execution, cancellation, and ZIP rollback
│  │  ├─ processing/          formats, keys, codec, storage file pipeline
│  │  └─ tests/               Engine, processing, source, and worker tests
│  ├─ capabilities/default.json  Minimal desktop permissions
│  └─ tauri.conf.json         Window, CSP, and build configuration
├─ tests/business.test.mjs    Boundary test between frontend and backend
├─ docs/
│  ├─ 发布说明.md             Windows single-file EXE release notes
│  └─ 架构与队列规则.md       Technology choices, queue rules, and file pipeline
├─ package.json               npm scripts and dependencies (build is the only Tauri single-file build entry)
├─ tsconfig.json              TypeScript configuration for the frontend
├─ tsconfig.node.json         TypeScript configuration for the Vite config
└─ vite.config.ts             Vite and Tauri dev-server configuration
```

### Architecture overview

```mermaid
flowchart LR
    UI["React UI<br/>src/App.tsx + components/"] -->|"Tauri invoke"| CMD["Rust commands<br/>src-tauri/src/commands.rs"]
    CMD --> ENGINE["Queue state transitions<br/>src-tauri/src/engine.rs"]
    CMD --> SCHED["Threads & global scheduling<br/>src-tauri/src/scheduler.rs"]
    SCHED --> WORKER["Queue execution<br/>src-tauri/src/worker.rs"]
    WORKER --> PROC["File pipeline<br/>src-tauri/src/processing/"]
    PROC --> OUT[("Output folder / ZIP")]
    WORKER -->|"queue-progress event"| UI
```

- Queue state lives in Rust. The frontend renders `EngineSnapshot` and sends Tauri commands instead of duplicating queue rules in components.
- Queue snapshots and progress events use camelCase fields (`queueId`, `processed`, `outputMode`, `globalPaused`, `globalRunning`).
- Main Tauri commands: `get_state`, `add_sources`, `start_queue`, `pause_queue`, `resume_queue`, `cancel_queue`, `retry_failed`, `remove_queue`, `global_start`, `global_pause`, `global_resume`, and `detect_key`.

## Documentation

- [Release notes (Chinese)](docs/发布说明.md)
- [Architecture and queue rules (Chinese)](docs/架构与队列规则.md)

## License

This project continues the upstream **MIT** license. See [LICENSE](LICENSE) for details.

- The original tool is copyright (c) 2016 Peter Dragicevic; this project and later modifications are copyright their respective contributors.
- When redistributing this project or a modified version, retain the copyright and permission notices in [LICENSE](LICENSE).
- Upstream projects, game assets, and third-party dependencies remain under their own licenses; this project grants no rights to any game assets.

## Contributing

Issues and pull requests are welcome. Before reporting a problem, please check whether it also exists upstream, and include as much of the following as possible:

- operating system version and app version / build source;
- RPG Maker version (MV / MZ), mode, and output type (Folder / ZIP);
- reproduction steps, error details, or relevant logs;
- if keys or game files are involved, redact them first and do not upload copyrighted game assets.

If you find this project useful, consider giving it a star to support maintenance.
