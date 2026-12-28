# format.ps1 — 代码格式化（Prettier）
# 流程：依赖预检（node_modules\prettier 缺失时提示先安装）→ npm run format
#   （prettier --write .，按 .prettierrc.json 写入修复全部可格式化文件）。
# 环境自愈：从 pwsh 7 的会话里被 npm 间接调用时，PSModulePath 继承的是 pwsh 7 的
#   模块路径，会让本脚本（Windows PowerShell 5.1）找不到内建 cmdlet；
#   重置为 5.1 自身的模块路径即可，不影响脚本其余逻辑。
param(
    [switch]$Check  # 只检查不写入（等价 npm run format:check），有未格式化文件时返回码 1
)
$env:PSModulePath = "$PSHOME\Modules"
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

function Fail([string]$msg) {
    Write-Host "[ERROR] $msg"
    exit 1
}

# ---------- STEP 0 依赖预检 ----------
if (-not (Test-Path -LiteralPath "node_modules\prettier")) {
    Fail "缺少 prettier 依赖。请先运行 安装依赖.bat（或 npm install）后重试。"
}

# ---------- STEP 1 格式化 ----------
if ($Check) {
    Write-Host "[STEP 1/1] 检查代码格式 (npm run format:check)..."
    npm run format:check
    if ($LASTEXITCODE -ne 0) {
        Fail "存在未格式化的文件。运行 格式化.bat（或 npm run format）修复后重试。"
    }
    Write-Host "[DONE] 所有文件格式符合规范。"
}
else {
    Write-Host "[STEP 1/1] 格式化全部文件 (npm run format)..."
    npm run format
    if ($LASTEXITCODE -ne 0) { Fail "格式化失败。" }
    Write-Host "[DONE] 格式化完成。"
}
exit 0
