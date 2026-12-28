# build.ps1 — 唯一交付目标：Tauri 打包的单文件桌面程序
# 流程：工具链与依赖预检（缺失时调 scripts\install.ps1 自愈）→ 格式检查门禁
#   （prettier --check，未格式化则中止）→ npm test（Node 业务边界测试门禁）
#   → npm run build（tauri build --no-bundle；beforeBuildCommand 执行 npm run build:web：
#   tsc --noEmit + vite build）→ 校验最终单文件 EXE 是否存在且体积正常。
# 说明：前端 dist/ 只是打包中间产物，不单独作为交付目标；Rust 单元测试由 测试.bat 负责。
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

# ---------- STEP 0/3 工具链与依赖预检 ----------
$missingTools = @(Get-MissingTools)
if ($missingTools.Count -gt 0) {
    Fail "缺少构建工具链：$($missingTools -join ', ')。请先按 README.md 的“环境要求”安装 Node.js 22+ 与 Rust stable（含 C++ Build Tools），再重试。"
}

# 判据与 install.ps1 一致；缺失时不在此处展开安装逻辑，统一调 install.ps1（单一实现）
if (-not (Test-ProjectDependencies)) {
    Write-Host "[STEP 0/3] npm 依赖缺失，调用 install.ps1 自愈..."
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "install.ps1")
    if ($LASTEXITCODE -ne 0) { Fail "依赖安装失败，无法继续构建。" }
}

# ---------- STEP 1/4 格式检查门禁 ----------
# prettier --check 最快失败，放在测试与构建之前；不自动修复，避免构建静默改动源文件。
if (Test-Path -LiteralPath "node_modules\prettier") {
    Write-Host "[STEP 1/4] 检查代码格式 (npm run format:check)..."
    npm run format:check
    if ($LASTEXITCODE -ne 0) {
        Fail "存在未格式化的文件。运行 格式化.bat（或 npm run format）修复后重试。"
    }
}
else {
    Write-Host "[STEP 1/4] 未安装 prettier，跳过格式检查（建议运行 安装依赖.bat）。"
}

# ---------- STEP 2/4 业务边界测试 ----------
Write-Host "[STEP 2/4] 运行 Node 业务边界测试 (npm test)..."
npm test
if ($LASTEXITCODE -ne 0) { Fail "Node 业务边界测试失败，已中止构建。" }

# ---------- STEP 3/4 构建 Tauri 单文件桌面程序 ----------
Write-Host "[STEP 3/4] 构建 Tauri 单文件桌面程序 (npm run build)..."
Write-Host "  beforeBuildCommand: npm run build:web (tsc --noEmit + vite build)"
npm run build
if ($LASTEXITCODE -ne 0) { Fail "Tauri 构建失败。" }

# ---------- STEP 4/4 校验单文件产物 ----------
Write-Host "[STEP 4/4] 校验单文件构建产物..."
if (-not (Test-Path -LiteralPath $WorkshopReleaseExe -PathType Leaf)) {
    Fail "未找到构建产物：$WorkshopReleaseExe。请检查 tauri.conf.json 的 mainBinaryName 与构建日志。"
}
$exe = Get-Item -LiteralPath $WorkshopReleaseExe
if ($exe.Length -lt 1MB) {
    Fail "构建产物异常偏小（$([math]::Round($exe.Length / 1MB, 2)) MB），可能未正确打包。"
}
Write-Host "  桌面单文件：$WorkshopReleaseExe（$([math]::Round($exe.Length / 1MB, 2)) MB）"

Write-Host "[DONE] 构建完成。单文件 EXE 可直接分发运行。"
exit 0
