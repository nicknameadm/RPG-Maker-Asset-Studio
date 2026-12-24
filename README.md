<div align="center">

# RPG Maker 资源工坊

**RPG Maker MV / MZ 资源解密与加密桌面工具**

Tauri 2 · Rust · React · TypeScript

[简体中文](README_ZH.md) | [English](README_EN.md)

</div>

> 单文件 EXE · 离线运行 · 简体中文 / English · Windows 桌面端

## 简介

**RPG Maker 资源工坊** 是一个面向 RPG Maker MV / MZ 的桌面资源处理工具，用于**解密和加密**游戏中的 PNG、OGG、M4A 资源；解密 PNG 时还支持无密钥恢复标准 PNG 文件头。

本项目由作者（外号网管 / nicknameadm）基于 [nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS) 的算法与资源处理能力，使用 **Tauri 2 + Rust + React + TypeScript** 实现：Rust 负责文件读写、格式转换、密钥检测和队列调度，React 负责界面呈现；发布形态为无需安装程序的单文件 EXE。

- 运行时不依赖 Node.js，也不需要联网。
- 所有处理均在本地完成，不上传游戏资源或密钥。
- 本项目仅用于学习、备份、汉化、移植、资源迁移等合法用途；请遵守相关游戏许可与法律法规，不要分发你不拥有权利的资源。

## 运行截图

**主界面与空队列**

![RPG Maker 资源工坊主界面](docs/images/main-window.png)

**多队列与处理设置**

![多队列处理界面](docs/images/queue-management.png)

## 功能特性

### 两种处理模式

| 模式 | 输入 | 输出 | 说明 |
| --- | --- | --- | --- |
| **解密** | `.rpgmvp` / `.png_`、`.rpgmvo` / `.ogg_`、`.rpgmvm` / `.m4a_` | 标准 `.png` / `.ogg` / `.m4a` | 默认只处理加密资源；选择“处理所有文件”后，普通资源以流式方式原样复制。解密 PNG 时密钥留空可无密钥恢复标准 PNG 头，音频解密需要密钥 |
| **加密** | `.png`、`.ogg`、`.m4a` | MV：`.rpgmvp` / `.rpgmvo` / `.rpgmvm`<br>MZ：`.png_` / `.ogg_` / `.m4a_` | 需要密钥；可选目标引擎 MV 或 MZ |

- 界面仅提供“解密”和“加密”两种处理模式；原“恢复”模式已合并进“解密”模式：解密加密 PNG 时将密钥留空，程序会直接将前 32 字节加密头替换为标准 PNG 文件头，无需密钥。其余加密资源（音频）仍需密钥。
- 支持 RPG Maker MV 与 MZ 的扩展名映射（`.rpgmvp` / `.rpgmvo` / `.rpgmvm` 与 `.png_` / `.ogg_` / `.m4a_`）。
- 处理过程中不生成图片预览或缩略图，结果直接写入目标文件夹或 ZIP。
- 左侧可选择“仅处理加密文件”或“处理所有文件”；全文件模式会并发流式复制普通文件。

### 密钥检测

- 密钥为 `System.json` 中 `encryptionKey` 字段对应的十六进制字符串，至少 16 字节（32 位十六进制字符）。
- 点击“检测 System.json”并选择文件即可读取密钥；底层同时支持从加密 PNG 文件头（前 32 字节）推导密钥。
- **解密模式**下密钥留空时，添加目录或文件会自动尝试：
  - 在游戏目录、其子目录（最多 5 层）及最多 5 级上级目录中查找 `data/System.json`、`www/data/System.json` 或 `System.json`；
  - 从目录或文件中的加密 PNG 文件头推导密钥。
- 未找到密钥时，明文资源仍会原样复制，加密资源单独失败并提示检测或填写密钥；补填密钥后可重试失败项。
- **加密模式**必须填写或检测到密钥，不会自动查找 `System.json`。

### 多队列与全局调度

- 每个被选中的目录形成独立队列；一次选择的多个单文件合并为一个“选中的文件”队列。
- 队列启动时固定其文件清单、处理模式、密钥、目标引擎、输出模式和输出位置；运行中新增的队列不参与当前轮次。
- 单队列支持开始、暂停、继续、取消、移除和重试失败项；队列面板还提供“顺序启动”“全部暂停”“继续全部”和“清空队列”。
- 暂停只阻止后续文件派发，当前文件安全写完后进入已暂停状态；继续时从第一个待处理文件开始，不重复处理成功项。
- 顺序启动只收集调用时处于“就绪”或“已取消”状态的队列，按列表顺序逐条运行；运行中新增的队列留到下一轮。
- 文件夹队列取消后保留已成功输出，重试只恢复失败项；ZIP 队列是一个整体归档，取消或失败后重新开始/重试会重建完整 ZIP。
- 重试失败项时使用界面当前填写的密钥。
- 清空队列会移除列表中的全部队列（包括运行中、已暂停和已完成的队列），并停止后续文件处理；尚未完成的 ZIP 临时归档会被丢弃，文件夹模式下当前文件可能已完成写入。

### 输出与可靠性

- 支持**文件夹**与 **ZIP** 两种输出方式；输出位置在左侧设置区选择，并随新建队列保存。
- 文件夹输出保留所选目录名及其下级目录结构；单文件队列直接输出到目标文件夹。
- 使用“顺序启动”时只需选择一个输出文件夹：文件夹队列写入该文件夹，ZIP 队列分别生成 `<队列名>.zip`。
- 写文件前先生成同目录 `.incomplete` 临时文件，完成并刷新程序缓冲后再重命名为最终文件；失败、取消或重命名出错时会清理临时文件。为避免每个小资源都强制等待物理磁盘同步，文件夹输出依赖操作系统缓存完成写入。
- 文件转换采用有界缓冲的流式读写，不把整个资源文件读入内存；ZIP 采用增量写入，完成并关闭归档后才重命名为最终 `.zip`。
- 所有输入文件只读，不会被修改；单个文件出错只标记当前项，其余任务继续处理。

### 桌面体验

- Windows 原生文件/文件夹选择、保存对话框，以及桌面文件拖放（支持一次拖入多个目录或文件）。
- 界面支持简体中文与 English 一键切换。
- 明亮 / 暗色主题自动跟随操作系统设置。
- 主界面不整体滚动：设置区与处理队列左右并排，即使窗口缩到最小尺寸（760×600）也保持双栏且整页不滚动，只有队列列表在独立窗格内滚动。
- 队列卡片的主要操作集中在右上角，错误详情可折叠；没有队列时显示引导步骤。

## 快速上手

1. 在左侧选择处理模式：**解密**或**加密**。解密 PNG 时可留空密钥以无密钥恢复标准 PNG 头；解密音频以及加密操作必需密钥。
2. 如已知密钥可直接填写，或点击“检测 System.json”选择文件自动读取。
3. 选择输出模式：**文件夹**或 **ZIP**；加密时选择目标引擎 **MV** 或 **MZ**。
4. 点击“添加文件夹”“添加文件”，或直接把游戏目录 / 资源文件拖入窗口。
5. 在左侧选择输出位置，然后在右侧“处理队列”中点击“开始”；也可以点击“顺序启动”一次运行多条队列。
6. 处理中可以暂停、继续或取消；失败项可展开“错误详情”，填写或检测新密钥后点击“重试失败项”。

## 项目来源与致谢

本项目的产品界面、队列管理与桌面架构采用当前仓库中的独立设计；解密与加密能力则建立在以下社区项目积累的算法实现和工作成果之上。列出项目关系是为了清楚说明来源与致谢，并不表示当前产品沿用其界面或整体架构：

```text
Petschko/RPG-Maker-MV-Decrypter（2016，原始项目）
        │
        ▼
linfen0/RPG-Maker-MV-Decrypter-Remaster（社区增强版）
        │
        ▼
nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS（作者开发的 NeutralinoJS 桌面项目）
        │
        ▼
RPG Maker 资源工坊（本项目，React + Tauri 2 重写）
```

1. **[Petschko/RPG-Maker-MV-Decrypter](https://github.com/Petschko/RPG-Maker-MV-Decrypter)**  
   Peter Dragicevic（Petschko）于 2016 年创建的上游项目，是本项目算法来源链的起点。感谢 Peter Dragicevic 及该项目贡献者提供的原始实现与 MIT 许可。

2. **[linfen0/RPG-Maker-MV-Decrypter-Remaster](https://github.com/linfen0/RPG-Maker-MV-Decrypter-Remaster)**  
   基于原始解密器持续开发的社区增强版。感谢 linfen0 及贡献者在算法工具、批量处理和本地化等方面的工作。

3. **[nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS)**  
   由本项目作者外号网管（nicknameadm）基于 Remaster 开发的下游项目。该项目继续承载并整理了算法处理能力，也实现了 NeutralinoJS 桌面应用功能；受 NeutralinoJS 性能瓶颈影响，该项目已停止维护，本仓库是其后续迁移项目。作者在此记录自己的前序工作，不将其写作对自己的致谢。

4. **RPG Maker 资源工坊（本项目）**  
   以作者维护的 NeutralinoJS 项目为算法与处理能力来源，使用 React + Tauri 2 + Rust 实现当前桌面应用。文件管线、密钥检测、队列状态与调度集中在 Rust 后端；界面和队列交互按本项目需求重新设计。

> 本项目是独立的社区衍生作品，并非 Petschko 或 linfen0 的官方发行版。算法来源与第三方依赖遵循各自适用的许可；本项目不主张上游算法成果为原创。

感谢 **Tauri、Rust、React、TypeScript、Vite**，以及 `tauri-plugin-dialog`、`zip-rs`、`walkdir`、`serde`、`hex`、`tempfile` 等开源项目及其维护者；也感谢所有提交问题、建议和代码的社区成员。

## 构建指南

### 环境要求

当前发布目标为 **Windows 桌面端单文件 EXE**。在 Windows 10/11 x64 上构建需要：

| 依赖 | 要求 |
| --- | --- |
| [Node.js](https://nodejs.org/) | 22 LTS 或更高版本（Vite 8 要求 Node.js 20.19+ 或 22.12+） |
| npm | 随 Node.js 安装；仓库包含 `package-lock.json`，推荐使用 `npm ci` |
| [Rust](https://www.rust-lang.org/tools/install) | 支持 Rust Edition 2024 的稳定版工具链（1.85 及以上） |
| C++ 构建工具 | Visual Studio Build Tools，安装“使用 C++ 的桌面开发”工作负载及 Windows SDK |
| [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) | 运行与调试桌面应用所需；Windows 10/11 通常已自带 |

- Tauri 2 的完整环境准备说明见：[Tauri Prerequisites](https://v2.tauri.app/start/prerequisites/)。
- 首次安装依赖和首次编译 Rust crate 需要联网；最终生成的 EXE 运行时无需 Node.js、Rust 或网络。

### 安装依赖

双击项目根目录的 `安装依赖.bat`，或在项目根目录执行：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install.ps1
```

脚本先检查 Node.js / Rust 工具链，再执行 `npm ci`（关键依赖完整时跳过）与 `cargo fetch --locked` 预取 Rust 依赖。

### 开发调试

双击 `调试.bat`，或在项目根目录执行：

```powershell
npm run dev:desktop
```

该命令会启动 Vite 开发服务器并打开 Tauri 桌面窗口，前端通过 Tauri IPC 调用 Rust 后端；修改前端代码即时热更新，关闭窗口即退出调试。

> `npm run dev` 只启动 Vite 前端开发服务器（`http://127.0.0.1:5173`），不包含 Rust 后端；在普通浏览器中无法调用文件对话框与队列命令，仅适合静态界面调试。

### 检查与测试

双击 `测试.bat` 可一次运行 Node 业务边界测试与 Rust 单元测试；也可以分别执行：

```powershell
# TypeScript 类型检查 + Vite 前端构建
npm run build:web

# Node 业务边界测试（tests/business.test.mjs）
npm test

# Rust 单元测试
npm run test:rust
```

日常 Rust 测试只运行包含业务测试的库目标，跳过没有测试的桌面二进制目标；需要验证全部 Cargo 测试目标时，可执行 `npm run test:rust:all`。

全量外部游戏样本测试和 ZIP 性能对照均为可选项，不依赖随仓库分发的 `TestGame`。外部解密测试需提供游戏输入目录、对应的解包目录和该游戏密钥：在 PowerShell 中设置 `$env:RPG_TEST_GAME`、`$env:RPG_TEST_UNPACKED`、`$env:RPG_TEST_KEY` 后执行 `npm run test:rust:fixture`。ZIP 对照设置 `$env:RPG_BENCH_INPUT`、`$env:RPG_BENCH_KEY` 后执行 `npm run bench:zip`；默认按扩展名选取较小的一个资源、每种策略一轮。设置 `$env:RPG_BENCH_FULL='1'` 可改为全量三轮。输出包括耗时和归档大小，临时文件位于 `src-tauri/target/benchmark-<进程号>`。

Rust 测试覆盖格式往返、短文件加解密、无密钥明文复制、伪造头校验、PNG 文件头密钥检测、从 `System.json` 发现密钥、队列事件序列化、目录输出保留所选顶层目录、ZIP 取消或失败后的完整重建等场景。

外部游戏样本对照为显式启用的可选测试，需要通过上述环境变量提供目录与密钥；常规 Rust 测试不要求任何游戏样本。

### 构建 Windows 单文件 EXE

双击 `构建.bat`，或在项目根目录执行：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build.ps1
```

脚本会在依赖缺失时自动调用 `scripts\install.ps1`，然后执行 `npm test` 与 `npm run build`。`npm run build` 是 `package.json` 中唯一的构建入口（等价于 `tauri build --no-bundle`），并通过 `beforeBuildCommand` 执行 `npm run build:web`（`tsc --noEmit && vite build`）。生成的发布文件位于：

```text
src-tauri/target/release/RPG Maker 资源工坊.exe
```

- 项目在 `src-tauri/tauri.conf.json` 中关闭了 Tauri 打包器（`bundle.active = false`），因此不会生成 MSI 或 NSIS 安装包。
- 生成的 EXE 是单文件绿色版，但目标电脑仍需有 **WebView2 Runtime** 才能运行。
- 首次构建需要编译全部 Rust 依赖，耗时明显长于后续增量构建。

### 清理

双击 `清理.bat`，或在项目根目录执行：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\cleanup.ps1
```

脚本会删除 `node_modules/`、`dist/`、`src-tauri/target/`、`src-tauri/gen/`、`.tmp/` 与日志等所有可再生产物，只保留项目源码骨架；之后用 `安装依赖.bat` / `构建.bat` 即可重新生成。

## 项目结构

```text
RPG Maker 资源工坊/
├─ 安装依赖.bat                薄启动器：工具链检查 + 安装 npm / Rust 依赖
├─ 构建.bat                    薄启动器：测试 + 构建单文件 EXE
├─ 清理.bat                    薄启动器：清理所有可再生产物
├─ 调试.bat                    薄启动器：Tauri 开发调试
├─ 测试.bat                    薄启动器：Node + Rust 测试
├─ scripts/
│  ├─ common.ps1               共享环境、工具链与依赖预检
│  ├─ install.ps1              npm ci + cargo fetch
│  ├─ build.ps1                测试 + Tauri 单文件构建 + 产物校验
│  ├─ cleanup.ps1              清理所有可再生产物
│  ├─ debug.ps1                tauri dev 调试入口
│  └─ test.ps1                 Node + Rust 测试入口
├─ src/                       React + TypeScript 前端
│  ├─ App.tsx                 页面编排、语言切换与交互流程
│  ├─ main.tsx                React 入口与样式装载
│  ├─ api.ts                  Tauri command / 事件封装与类型定义
│  ├─ config.ts               处理模式、输出模式与目标引擎配置
│  ├─ i18n.ts                 中英文界面文案
│  ├─ icons.tsx               内联 SVG 图标
│  ├─ components/             标题栏、控制面板、队列面板与队列卡片等组件
│  ├─ hooks/                  useEngine、useDragDrop、useNotice、useSettings
│  ├─ lib/                    dialogs（文件对话框）、progress（进度派生）
│  └─ styles/                 tokens、base、layout、controls、buttons、queue、feedback、responsive
├─ src-tauri/                 Tauri 2 / Rust 后端
│  ├─ src/
│  │  ├─ lib.rs               Tauri 入口与命令注册
│  │  ├─ main.rs              桌面可执行入口
│  │  ├─ commands.rs          Tauri 命令与进度事件派发
│  │  ├─ engine.rs            队列状态变换与启动前校验
│  │  ├─ model.rs             快照、事件与内部状态类型
│  │  ├─ scheduler.rs         工作线程与全局顺序调度
│  │  ├─ sources.rs           路径扫描、分组与自动密钥探测
│  │  ├─ worker.rs            队列执行、取消与 ZIP 回滚
│  │  ├─ processing/          formats、keys、codec、storage 文件管线
│  │  └─ tests/               引擎、处理、来源与执行器测试
│  ├─ capabilities/default.json  桌面端最小权限
│  └─ tauri.conf.json         窗口、CSP 与构建配置
├─ tests/business.test.mjs    前端与后端边界的业务测试
├─ docs/
│  ├─ 发布说明.md             Windows 单文件 EXE 发布说明
│  └─ 架构与队列规则.md       技术选型、队列规则与文件管线
├─ package.json               npm 脚本与依赖（build 为唯一 Tauri 单文件构建入口）
├─ tsconfig.json              前端 TypeScript 配置
├─ tsconfig.node.json         Vite 配置的 TypeScript 配置
└─ vite.config.ts             Vite 与 Tauri 开发服务器配置
```

### 架构概览

```mermaid
flowchart LR
    UI["React UI<br/>src/App.tsx + components/"] -->|"Tauri invoke"| CMD["Rust commands<br/>src-tauri/src/commands.rs"]
    CMD --> ENGINE["队列状态变换<br/>src-tauri/src/engine.rs"]
    CMD --> SCHED["线程与全局调度<br/>src-tauri/src/scheduler.rs"]
    SCHED --> WORKER["队列执行<br/>src-tauri/src/worker.rs"]
    WORKER --> PROC["文件管线<br/>src-tauri/src/processing/"]
    PROC --> OUT[("输出文件夹 / ZIP")]
    WORKER -->|"queue-progress 事件"| UI
```

- 队列状态集中在 Rust 领域模型中，前端只渲染 `EngineSnapshot` 并发送 Tauri command，不在组件中复制队列状态规则。
- 队列快照与进度事件统一使用驼峰命名字段（如 `queueId`、`processed`、`outputMode`、`globalPaused`、`globalRunning`）。
- 主要 Tauri 命令：`get_state`、`add_sources`、`start_queue`、`pause_queue`、`resume_queue`、`cancel_queue`、`retry_failed`、`remove_queue`、`global_start`、`global_pause`、`global_resume`、`detect_key`。

## 相关文档

- [发布说明](docs/发布说明.md)
- [架构与队列规则](docs/架构与队列规则.md)

## 许可

本项目沿用上游项目的 **MIT** 许可，详见 [LICENSE](LICENSE)。

- 原始工具的版权归 Peter Dragicevic（2016）所有；本项目及后续修改的版权归各贡献者所有。
- 再分发本项目或基于它修改的版本时，请保留 [LICENSE](LICENSE) 中的版权声明与许可声明。
- 上游项目、游戏资源与第三方依赖仍分别遵循其原有许可；本项目不授予任何游戏资源的版权。

## 参与贡献

欢迎通过 Issue 和 Pull Request 参与改进。提交问题前，建议先确认问题是否同样存在于上游项目，并尽量附上以下信息：

- 操作系统版本与程序版本 / 构建来源；
- RPG Maker 版本（MV / MZ）、处理模式、输出方式（文件夹 / ZIP）；
- 可复现步骤、错误详情或相关日志；
- 涉及密钥或游戏文件时，请先脱敏，不要上传受版权保护的游戏资源。

如果这个项目对你有帮助，欢迎点一个 Star 支持后续维护。
