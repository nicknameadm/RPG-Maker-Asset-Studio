<div align="center">

# RPG Maker Asset Studio

**A desktop tool for decrypting and encrypting RPG Maker MV / MZ assets**

Tauri 2 · Rust · Solid · TypeScript

[English](README_EN.md) | [简体中文](README_ZH.md)

</div>

> Single-file EXE · Offline · Simplified Chinese / English · Windows desktop

## What is this

A desktop tool for RPG Maker MV / MZ that **decrypts and encrypts** PNG, OGG, and M4A game assets. Decrypting a PNG doesn't even need a key — the encrypted header is simply swapped back for the standard PNG header.

- One exe and you're set: no installer, no Node.js, no internet.
- Everything runs locally; game assets and keys never leave your machine.
- For lawful uses only (learning, backups, localization, porting, asset migration). Respect game licenses and the law; don't redistribute assets you don't own.

Technically, this project is built by its author (外号网管 / nicknameadm) with **Tauri 2 + Rust + Solid + TypeScript**: Rust handles file I/O, format conversion, key detection, and queue scheduling; Solid renders the UI and updates only the parts of the interface that actually change, thanks to fine-grained reactivity. The algorithms come from the author's earlier [RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS) project — see [origins and credits](#project-origins-and-acknowledgements).

## Screenshots

![Main window](docs/images/main-window.png)

![Multiple queues](docs/images/queue-management.png)

## Features

### Decrypt and encrypt

| Mode        | Input                                                         | Output                                                                   | Notes                                                                                                                                                               |
| ----------- | ------------------------------------------------------------- | ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Decrypt** | `.rpgmvp` / `.png_`, `.rpgmvo` / `.ogg_`, `.rpgmvm` / `.m4a_` | Standard `.png` / `.ogg` / `.m4a`                                        | Only encrypted files by default (plain files can be stream-copied optionally). Leave the key empty to restore the standard PNG header; audio decryption needs a key |
| **Encrypt** | `.png`, `.ogg`, `.m4a`                                        | MV: `.rpgmvp` / `.rpgmvo` / `.rpgmvm`<br>MZ: `.png_` / `.ogg_` / `.m4a_` | Needs a key; target engine MV or MZ                                                                                                                                 |

- Decrypting a PNG with an empty key replaces the first 16 bytes of the encrypted header with the standard PNG header; audio decryption still requires a key.
- No previews are generated during processing; results go straight into the destination folder or ZIP, which keeps things fast and memory-light.

### Key detection

The key is the hexadecimal string in the game's `System.json` (`encryptionKey` field, at least 32 hexadecimal characters). You can:

- paste it yourself;
- click **Detect System.json** and pick the file;
- or leave it empty and just add files — in Decrypt mode the app first checks common locations in the game folder and up to 5 ancestor folders (`data/System.json`, `www/data/System.json`, `System.json` at the root), then walks up to 5 levels below the folder; if that still fails, it scans the folder for encrypted PNGs and derives the key from their file header (directly added files try their own header first).

Without a key: with the ALL-files scope, plain files are still copied and encrypted files fail individually with a hint. Fill in the key and hit **Retry failed**. Encrypt mode never searches for a key automatically — enter one first; if left empty, tasks fail with a hint and can be retried after filling it in.

### Multiple queues

- Each selected folder becomes its own queue; files selected together form one "Selected files" queue.
- Each queue can start, pause, resume, cancel, remove, and retry failed items; **Start sequentially** runs every queue in one go.
- The default output location can be set at the top of the queue pane: queues without their own output path follow it (ZIP output becomes `<default>\<queue name>.zip`), and clicking a queue's output path overrides it for that queue only.
- A queue freezes its file list and settings when it starts — later changes don't affect running queues.
- All folder queues share one global worker pool (thread count is twice the CPU parallelism, clamped to 4–8); each folder queue keeps up to 8 files in flight and refills a slot as soon as one finishes, while ZIP queues write sequentially. At most 2 queues are active per disk (drive letter or volume) at a time; extra queues wait their turn.
- Pausing waits for files already in flight to finish writing safely, and resuming never reprocesses completed files.
- Cancelling a folder queue deletes the files it has written (unrelated files in the output folder are untouched) and resets every task to pending; restarting processes everything from scratch. A ZIP queue is one unit — cancelling discards the temp archive, and retrying rebuilds the whole ZIP.

### Output and reliability

- Two output modes: **Folder** (keeps directory structure) and **ZIP** (written incrementally, finalized only when everything succeeds).
- New output files are streamed straight to their destination path. If the destination already exists, the output is written to an `.incomplete` temp file next to it and renamed over it on success — a failure never leaves half a file behind or damages an existing file.
- Streaming I/O with bounded buffers: no asset is ever loaded into memory whole.
- Input files are read-only, and one failed file never blocks the rest.

### Interface and theme

- The theme button in the header cycles through System / Light / Dark. System is the default and follows OS light/dark changes live; choosing Light or Dark is remembered, and switching back to System clears the preference.
- Simplified Chinese and English can be switched instantly.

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
nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS (author's NeutralinoJS desktop project, now in limited development)
        │
        ▼
RPG Maker Asset Studio (this project, Solid + Tauri 2)
```

- **[Petschko/RPG-Maker-MV-Decrypter](https://github.com/Petschko/RPG-Maker-MV-Decrypter)**: created by Peter Dragicevic in 2016 — the starting point of all algorithms here.
- **[linfen0/RPG-Maker-MV-Decrypter-Remaster](https://github.com/linfen0/RPG-Maker-MV-Decrypter-Remaster)**: the community enhanced edition of the original project.
- **[RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS)**: the author's own previous project, now in limited development (occasional maintenance only) due to NeutralinoJS performance and memory limits on large asset batches — the direct predecessor of this app.
- Also thanks to the maintainers of **Tauri, Rust, Solid, TypeScript, Vite** and `tauri-plugin-dialog`, `zip-rs`, `walkdir`, `serde`, `hex`, `tempfile`, and other open-source projects.

This is an independent community derivative, not an official release by Petschko or linfen0; upstream algorithm work is not claimed as original here. All sources and dependencies remain under their own licenses.

## Building

The release target is a **single-file Windows EXE** for Windows 10/11 x64. Building requires:

| Dependency                                                                   | Requirement                                                             |
| ---------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| [Node.js](https://nodejs.org/)                                               | 22 LTS or newer (Vite 8 requires 20.19+ or 22.12+)                      |
| [Rust](https://www.rust-lang.org/tools/install)                              | 1.85 or newer (Edition 2024)                                            |
| C++ build tools                                                              | Visual Studio Build Tools: "Desktop development with C++" + Windows SDK |
| [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) | Needed to run the app; usually preinstalled on Win10/11                 |

The first dependency install and first Rust build need internet; the built exe needs nothing.

Daily operations are the five launchers in the repository root — just double-click:

| Launcher       | Purpose                                                                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `安装依赖.bat` | Checks the Node.js / Rust toolchain, then runs `npm ci` + `cargo fetch --locked`                                                          |
| `调试.bat`     | Opens the Tauri desktop window for debugging, with frontend hot reload                                                                    |
| `测试.bat`     | Runs Node boundary tests + Rust unit tests                                                                                                |
| `构建.bat`     | Auto-installs missing dependencies, runs the Node boundary tests, then builds the single-file EXE (Rust unit tests are run by `测试.bat`) |
| `清理.bat`     | Removes all regenerable outputs (`node_modules`, `dist`, `target`, …)                                                                     |

If you prefer the command line, the corresponding scripts are `scripts/install.ps1`, `scripts/debug.ps1`, `scripts/test.ps1`, `scripts/build.ps1`, and `scripts/cleanup.ps1`; for debugging you can also run `npm run dev:desktop` (`npm run dev` starts the frontend only — file dialogs and queues don't work in a plain browser).

The build output is:

```text
src-tauri/target/release/RPG Maker 资源工坊.exe
```

It's a single portable file, but the target machine needs WebView2 Runtime. The Tauri bundler is disabled (`bundle.active = false`), so no installer is produced. The first build compiles all Rust dependencies and is slow; later builds are incremental.

> Optional tests: an external-game fixture check (set `$env:RPG_TEST_GAME`, `$env:RPG_TEST_UNPACKED`, `$env:RPG_TEST_KEY`, then run `npm run test:rust:fixture`) and a ZIP benchmark (`$env:RPG_BENCH_INPUT`, `$env:RPG_BENCH_KEY`, then run `npm run bench:zip`). Regular tests need no game samples.

## Project structure

```text
RPG Maker Asset Studio/
├─ *.bat / scripts/           Five launchers and their PowerShell scripts
├─ src/                       Solid + TypeScript frontend
│  ├─ App.tsx                 Page composition
│  ├─ api.ts                  Tauri command / event wrappers
│  ├─ components/ hooks/ lib/ UI components, reactive state, snapshot merging, dialogs, progress
│  └─ styles/                 Styles
├─ src-tauri/                 Tauri 2 / Rust backend
│  ├─ src/commands.rs         Tauri commands and progress events
│  ├─ src/engine.rs           Queue state transitions
│  ├─ src/pools.rs            Global file worker pool and per-device queue limiting
│  ├─ src/scheduler.rs        Queue launch and global sequential scheduling
│  ├─ src/worker.rs           Queue execution, cancellation, ZIP rollback
│  ├─ src/sources.rs          Path scanning and automatic key discovery
│  ├─ src/processing/         Format, key, codec, storage pipeline
│  └─ tauri.conf.json         Window, CSP, and build configuration
├─ tests/business.test.mjs    Frontend/backend boundary test
├─ tests/engineState.test.mjs Snapshot merger unit tests (frontend)
├─ tests/version.test.mjs     Version consistency test
└─ docs/                      Release notes, architecture and queue rules (Chinese)
```

Module responsibilities, frontend/backend split, frontend reactivity design, and queue rules are documented in [Architecture and queue rules](docs/架构与队列规则.md) (Chinese); release format in [Release notes](docs/发布说明.md) (Chinese) and version history in [CHANGELOG](CHANGELOG.md).

## Contributing

Issues and PRs are welcome. When reporting a problem, please include: OS and app version, RPG Maker version (MV/MZ), mode and output type, reproduction steps, and error details. Redact keys and game files, and never upload copyrighted game assets.

If you find this project useful, consider giving it a star.

## License

This project continues the upstream **MIT** license — see [LICENSE](LICENSE). The original tool is copyright (c) 2016 Peter Dragicevic; retain the copyright and license notices when redistributing. This project grants no rights to any game assets.
