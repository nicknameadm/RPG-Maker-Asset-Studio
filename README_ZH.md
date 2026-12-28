<div align="center">

# RPG Maker 资源工坊

**RPG Maker MV / MZ 资源解密与加密桌面工具**

Tauri 2 · Rust · Solid · TypeScript

[简体中文](README_ZH.md) | [English](README_EN.md)

</div>

> 单文件 EXE · 离线运行 · 简体中文 / English · Windows 桌面端

## 这是什么

一个 RPG Maker MV / MZ 的桌面工具，用来**解密和加密**游戏里的 PNG、OGG、M4A 资源。解密 PNG 时甚至可以不用密钥——直接把加密文件头换回标准 PNG 文件头。

- 下载一个 exe 就能用：不用安装、不用 Node.js、不用联网。
- 所有处理都在本地完成，游戏资源和密钥不会上传到任何地方。
- 仅用于学习、备份、汉化、移植、资源迁移等合法用途；请遵守游戏许可和法律法规，不要分发你没有权利的资源。

技术上，本项目由作者（外号网管 / nicknameadm）用 **Tauri 2 + Rust + Solid + TypeScript** 构建：Rust 负责文件读写、格式转换、密钥检测和队列调度，Solid 负责界面，借助细粒度响应式只更新发生变化的界面部分。算法和处理能力来自作者此前的 [RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS) 项目，详见文末[来源与致谢](#项目来源与致谢)。

## 界面截图

![主界面](docs/images/main-window.png)

![多队列处理](docs/images/queue-management.png)

## 能做什么

### 解密和加密

| 模式     | 输入                                                          | 输出                                                                     | 说明                                                                                                     |
| -------- | ------------------------------------------------------------- | ------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------- |
| **解密** | `.rpgmvp` / `.png_`、`.rpgmvo` / `.ogg_`、`.rpgmvm` / `.m4a_` | 标准 `.png` / `.ogg` / `.m4a`                                            | 默认只处理加密文件（普通文件可选流式复制）。解密 PNG 时密钥留空即可恢复标准 PNG 文件头；音频解密需要密钥 |
| **加密** | `.png`、`.ogg`、`.m4a`                                        | MV：`.rpgmvp` / `.rpgmvo` / `.rpgmvm`<br>MZ：`.png_` / `.ogg_` / `.m4a_` | 需要密钥；可选目标引擎 MV 或 MZ                                                                          |

- 解密 PNG 时把密钥留空，程序会直接把前 16 字节加密头换成标准 PNG 头；音频解密仍需要密钥。
- 处理过程中不生成预览图，结果直接写进目标文件夹或 ZIP，又快又省内存。

### 密钥检测

密钥是游戏 `System.json` 里 `encryptionKey` 字段的十六进制字符串（至少 32 个十六进制字符）。你可以：

- 手动粘贴密钥；
- 点“检测 System.json”选文件自动读取；
- 或者什么都不填直接添加文件——解密模式下程序会先查游戏目录及其上 5 层以内常见位置的 `System.json`（`data/System.json`、`www/data/System.json`、根目录 `System.json`），再在目录下最多 5 层范围内查找；仍找不到时扫描目录里的加密 PNG，从文件头推算密钥（直接添加单个文件时也会先尝试从该文件推算）。

找不到密钥时：选择“处理所有文件”时没加密的文件照常复制，加密的文件单独失败并提示你补密钥；填好密钥后点“重试失败项”即可。加密模式不会自动查找密钥，请先填写——未填写时任务会失败并提示，补填后同样可以重试失败项。

### 多队列处理

- 每选一个目录就是一条独立队列，一次选中的多个文件合成一条“选中的文件”队列。
- 每条队列可以单独开始、暂停、继续、取消、移除、重试失败项；也可以用“顺序启动”一次跑完所有队列。
- 队列顶部可设置“默认输出位置”：没有单独设置输出位置的队列统一使用它（ZIP 输出生成在默认位置下、以队列名命名的 `.zip`），点击卡片上的输出路径可以只修改该队列的位置。
- 队列启动时会“定格”当时的文件清单和设置，之后改设置不影响已启动的队列。
- 并发运行时，所有文件夹队列共享一个全局工作线程池（线程数取 CPU 并行度的 2 倍并限制在 4–8），每个文件夹队列最多保持 8 个在途文件、完成一个立刻补位，ZIP 队列按顺序写入；同一块磁盘（盘符或卷）上最多同时有 2 条活跃队列，超出的队列会排队等待。
- 暂停会把正在处理的文件安全写完再停，继续时不会重复处理已完成文件。
- 取消文件夹队列会删除本队列已写入的输出文件（输出目录里无关的文件不受影响），任务全部重置为待处理，重新开始即从头处理；ZIP 队列是整体，取消会丢弃临时归档，重试时重建整个 ZIP。

### 输出与可靠性

- 两种输出方式：**文件夹**（保留目录结构）和 **ZIP**（边处理边写入，全部完成后才生成最终文件）。
- 新输出的文件直接流式写入目标路径；如果目标已存在，则先写同目录 `.incomplete` 临时文件、成功后再改名覆盖——中途出错不会留下半个坏文件，也不会破坏原有文件。
- 流式读写，不把整个文件塞进内存，多大的资源都处理得动。
- 输入文件只读不动，单个文件出错不影响其余任务。

### 界面与主题

- 顶部主题按钮在“跟随系统 / 亮色 / 暗色”之间循环切换，默认跟随系统并实时响应系统明暗变化；选择亮色或暗色后会被记住，切回跟随系统时清除偏好。
- 界面支持简体中文与 English 即时切换。

## 快速上手

1. 左侧选模式：**解密**或**加密**（解密 PNG 可以不填密钥）。
2. 填密钥，或点“检测 System.json”自动读，或者干脆不填让它自己找。
3. 选输出方式：**文件夹**或 **ZIP**；加密时还要选目标引擎 **MV** 或 **MZ**。
4. 点“添加文件夹”/“添加文件”，或直接把游戏目录拖进窗口。
5. 右侧队列点“开始”；多条队列也可以点“顺序启动”一次跑完。
6. 中途可以暂停、继续、取消；失败项展开“错误详情”，补好密钥点“重试失败项”。

## 项目来源与致谢

本项目的界面和架构是独立设计的，解密加密算法则站在这些社区项目的肩膀上：

```text
Petschko/RPG-Maker-MV-Decrypter（2016，原始项目）
        │
        ▼
linfen0/RPG-Maker-MV-Decrypter-Remaster（社区增强版）
        │
        ▼
nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS（作者的 NeutralinoJS 桌面项目，已转为受限开发）
        │
        ▼
RPG Maker 资源工坊（本项目，Solid + Tauri 2）
```

- **[Petschko/RPG-Maker-MV-Decrypter](https://github.com/Petschko/RPG-Maker-MV-Decrypter)**：Peter Dragicevic 2016 年创建的原始项目，一切算法的起点。
- **[linfen0/RPG-Maker-MV-Decrypter-Remaster](https://github.com/linfen0/RPG-Maker-MV-Decrypter-Remaster)**：基于原版的社区增强版。
- **[RPG-Maker-MV-Decrypter-NeutralinoJS](https://github.com/nicknameadm/RPG-Maker-MV-Decrypter-NeutralinoJS)**：作者自己的前一个项目，因 NeutralinoJS 在大批量资源处理上的性能与内存瓶颈转为受限开发（仅偶发维护），是本项目的前身。
- 同时感谢 **Tauri、Rust、Solid、TypeScript、Vite** 及 `tauri-plugin-dialog`、`zip-rs`、`walkdir`、`serde`、`hex`、`tempfile` 等开源项目的维护者。

本项目是独立的社区衍生作品，不是 Petschko 或 linfen0 的官方发行版；上游算法成果不主张为本项目原创。各来源与依赖遵循各自许可。

## 构建

发布目标是 **Windows 10/11 x64 单文件 EXE**。构建需要：

| 依赖                                                                         | 要求                                                           |
| ---------------------------------------------------------------------------- | -------------------------------------------------------------- |
| [Node.js](https://nodejs.org/)                                               | 22 LTS 或更高（Vite 8 要求 20.19+ 或 22.12+）                  |
| [Rust](https://www.rust-lang.org/tools/install)                              | 1.85 及以上（Edition 2024）                                    |
| C++ 构建工具                                                                 | Visual Studio Build Tools：“使用 C++ 的桌面开发” + Windows SDK |
| [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) | 运行桌面应用所需，Win10/11 一般自带                            |

首次装依赖和首次编译需要联网；构建出来的 exe 什么都不需要。

日常操作使用根目录的五个 bat 脚本，双击即可：

| 命令           | 作用                                                                                          |
| -------------- | --------------------------------------------------------------------------------------------- |
| `安装依赖.bat` | 检查 Node.js / Rust 工具链，然后运行 `npm ci` + `cargo fetch --locked`                        |
| `调试.bat`     | 打开 Tauri 桌面窗口调试，前端代码热更新                                                       |
| `测试.bat`     | 运行 Node 业务测试 + Rust 单元测试                                                            |
| `构建.bat`     | 缺依赖会先自动安装，运行 Node 业务边界测试后构建单文件 EXE（Rust 单元测试由 `测试.bat` 负责） |
| `清理.bat`     | 删除所有可再生产物（`node_modules`、`dist`、`target` 等）                                     |

不想用 bat 的话，对应脚本是 `scripts/install.ps1`、`scripts/debug.ps1`、`scripts/test.ps1`、`scripts/build.ps1`、`scripts/cleanup.ps1`；开发调试也可以直接运行 `npm run dev:desktop`（`npm run dev` 只启动前端，浏览器里无法使用文件对话框和队列）。

构建产物：

```text
src-tauri/target/release/RPG Maker 资源工坊.exe
```

这是单文件绿色版，但目标电脑需要 WebView2 Runtime。项目关闭了 Tauri 打包器（`bundle.active = false`），所以不会生成安装包。首次构建要编译全部 Rust 依赖，会比较慢，之后就是增量构建。

> 可选测试：外部游戏样本对照（设置 `$env:RPG_TEST_GAME`、`$env:RPG_TEST_UNPACKED`、`$env:RPG_TEST_KEY` 后跑 `npm run test:rust:fixture`）和 ZIP 性能基准（`$env:RPG_BENCH_INPUT`、`$env:RPG_BENCH_KEY` 后跑 `npm run bench:zip`）。常规测试不需要任何游戏样本。

## 项目结构

```text
RPG Maker 资源工坊/
├─ *.bat / scripts/           五个启动脚本及其 PowerShell 脚本
├─ src/                       Solid + TypeScript 前端
│  ├─ App.tsx                 页面编排
│  ├─ api.ts                  Tauri 命令 / 事件封装
│  ├─ components/ hooks/ lib/ 界面组件、响应式状态、快照合并、对话框与进度
│  └─ styles/                 样式
├─ src-tauri/                 Tauri 2 / Rust 后端
│  ├─ src/commands.rs         Tauri 命令与进度事件
│  ├─ src/engine.rs           队列状态变换
│  ├─ src/pools.rs            全局文件线程池与设备并发限流
│  ├─ src/scheduler.rs        队列启动与全局顺序调度
│  ├─ src/worker.rs           队列执行、取消与 ZIP 回滚
│  ├─ src/sources.rs          路径扫描与自动密钥探测
│  ├─ src/processing/         格式、密钥、转换、存储管线
│  └─ tauri.conf.json         窗口、CSP 与构建配置
├─ tests/business.test.mjs    前后端边界测试
├─ tests/engineState.test.mjs 前端快照合并器测试
├─ tests/version.test.mjs     版本号一致性测试
└─ docs/                      发布说明、架构与队列规则
```

模块职责、前后端分工、前端响应式设计与队列规则见 [架构与队列规则](docs/架构与队列规则.md)；发布形式见 [发布说明](docs/发布说明.md)，版本变更见 [CHANGELOG](CHANGELOG.md)。

## 参与贡献

欢迎 Issue 和 PR。提问题时请附上：操作系统和程序版本、RPG Maker 版本（MV/MZ）、处理模式和输出方式、复现步骤和错误详情。涉及密钥或游戏文件请先脱敏，不要上传受版权保护的游戏资源。

觉得有用的话，欢迎点个 Star。

## 许可

本项目沿用上游的 **MIT** 许可，见 [LICENSE](LICENSE)。原始工具版权归 Peter Dragicevic（2016）所有；再分发时请保留版权与许可声明。本项目不授予任何游戏资源的版权。
