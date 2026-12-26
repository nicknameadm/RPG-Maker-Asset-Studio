# debug.ps1 — 开发调试入口：Vite dev server + Tauri 桌面窗口
# 流程：工具链与依赖预检（缺失时调 scripts\install.ps1 自愈）→ npm run dev:desktop（tauri dev）
# 改动 src/ 后 Vite 即时热更新，改动 src-tauri/ 后 Tauri 自动重编译；关闭应用窗口后脚本随之退出。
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

# ---------- STEP 1/2 工具链与依赖预检 ----------
$missingTools = @(Get-MissingTools)
if ($missingTools.Count -gt 0) {
    Fail "缺少构建工具链：$($missingTools -join ', ')。请先按 README.md 的“环境要求”安装 Node.js 22+ 与 Rust stable（含 C++ Build Tools），再重试。"
}

if (-not (Test-ProjectDependencies)) {
    Write-Host "[STEP 1/2] npm 依赖缺失，调用 install.ps1 自愈..."
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "install.ps1")
    if ($LASTEXITCODE -ne 0) { Fail "依赖安装失败，无法进入调试。" }
}

# ---------- STEP 2/2 启动开发模式 ----------
Write-Host "[STEP 2/2] 启动 Vite dev server + Tauri 窗口 (npm run dev:desktop)..."
Write-Host "  修改 src/ 后窗口即时热更新；关闭应用窗口即退出调试。"
npm run dev:desktop
if ($LASTEXITCODE -ne 0) { Fail "开发模式异常退出。" }

Write-Host "[DONE] 调试会话结束。"
exit 0
