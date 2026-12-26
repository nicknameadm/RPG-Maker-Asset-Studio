# install.ps1 — 安装依赖：npm 依赖 + Rust crate（与构建解耦的独立入口）
# 流程：工具链预检（node/npm/cargo/rustc）→ npm ci（关键依赖齐全则跳过）
#   → cargo fetch --locked（按 Cargo.lock 预取 Rust 依赖，首次完整编译留给 build.ps1）
# 说明：Rust 工具链与 C++ Build Tools 属于系统级前置条件，本脚本只检查并给出提示，
#   不自动改动系统环境；缺失时先按 README.md 的“环境要求”安装。
$env:PSModulePath = "$PSHOME\Modules"
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
. (Join-Path $PSScriptRoot "common.ps1")
Initialize-WorkshopEnvironment
Initialize-ToolchainPath

function Fail([string]$msg) {
    Write-Host "[ERROR] $msg"
    exit 1
}

# ---------- STEP 0 工具链预检 ----------
$missingTools = @(Get-MissingTools)
if ($missingTools.Count -gt 0) {
    Fail "缺少构建工具链：$($missingTools -join ', ')。请先安装 Node.js 22+ 与 Rust stable（含 Visual Studio C++ Build Tools / Windows SDK），再重新运行 安装依赖.bat。"
}

# ---------- STEP 1/2 npm 依赖 ----------
# 关键路径齐全即视为依赖完整（与 build.ps1 / debug.ps1 同一判据）；
# 完整时跳过 npm ci，让本脚本可以当“快速修复入口”反复运行。
if (-not (Test-ProjectDependencies)) {
    Write-Host "[STEP 1/2] 安装 npm 依赖 (npm ci)..."
    npm ci
    if ($LASTEXITCODE -ne 0) { Fail "npm ci 失败。请检查网络后重试，或手工运行 npm ci 查看完整错误。" }
}
else {
    Write-Host "[STEP 1/2] npm 依赖完整，跳过 npm ci。"
}

# ---------- STEP 2/2 Rust 依赖 ----------
# cargo fetch 只下载 Cargo.lock 锁定的 crate 到本地缓存，不编译；--locked 保证不改写锁文件。
Write-Host "[STEP 2/2] 预取 Rust 依赖 (cargo fetch --locked)..."
cargo fetch --manifest-path src-tauri\Cargo.toml --locked
if ($LASTEXITCODE -ne 0) { Fail "cargo fetch 失败。请检查网络与 src-tauri\Cargo.lock 是否完整。" }

Write-Host "[DONE] 依赖就绪。构建用 构建.bat，调试用 调试.bat。"
exit 0
