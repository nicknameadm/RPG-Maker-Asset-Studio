# test.ps1 — 完整测试入口：Node 业务边界测试 + Rust 单元测试
# 流程：工具链与依赖预检（缺失时调 scripts\install.ps1 自愈）→ npm test → npm run test:rust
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

# ---------- STEP 0 工具链与依赖预检 ----------
$missingTools = @(Get-MissingTools)
if ($missingTools.Count -gt 0) {
    Fail "缺少构建工具链：$($missingTools -join ', ')。请先按 README.md 的“环境要求”安装 Node.js 22+ 与 Rust stable（含 C++ Build Tools），再重试。"
}

if (-not (Test-ProjectDependencies)) {
    Write-Host "[STEP 0/2] npm 依赖缺失，调用 install.ps1 自愈..."
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "install.ps1")
    if ($LASTEXITCODE -ne 0) { Fail "依赖安装失败，无法运行测试。" }
}

# ---------- STEP 1/2 Node 业务边界测试 ----------
Write-Host "[STEP 1/2] 运行 Node 业务边界测试 (npm test)..."
npm test
if ($LASTEXITCODE -ne 0) { Fail "Node 业务边界测试失败。" }

# ---------- STEP 2/2 Rust 单元测试 ----------
Write-Host "[STEP 2/2] 运行 Rust 单元测试 (npm run test:rust)..."
npm run test:rust
if ($LASTEXITCODE -ne 0) { Fail "Rust 单元测试失败。" }

Write-Host "[DONE] 全部测试通过。"
exit 0
