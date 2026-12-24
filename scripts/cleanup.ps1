# cleanup.ps1 — 删除所有可再生产物，仅保留项目源码骨架
# 删除项均可由 安装依赖.bat / 构建.bat 重新生成：
#   node_modules/        npm ci 生成的依赖
#   dist/                Vite 前端构建产物（Tauri 打包中间产物）
#   src-tauri/target/    Cargo / Tauri 编译缓存与最终单文件 EXE
#   src-tauri/gen/       Tauri 构建期生成的 schema 等
#   .tmp/ 与 *.log       临时文件与日志
# 保留：src/、src-tauri/src/、src-tauri/icons/、src-tauri/capabilities/、tests/、docs/、
#   scripts/、根目录薄启动器、配置与锁文件（package-lock.json、Cargo.lock）。
$env:PSModulePath = "$PSHOME\Modules"
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
. (Join-Path $PSScriptRoot "common.ps1")
Initialize-WorkshopEnvironment

Write-Host "[CLEAN] 正在清理所有可再生产物..."

$items = @(
    "node_modules",
    "dist",
    "src-tauri\target",
    "src-tauri\gen",
    ".tmp"
)

foreach ($item in $items) {
    if (Test-Path -LiteralPath $item) {
        Write-Host "  - $item"
        Remove-Item -LiteralPath $item -Recurse -Force
    }
}

# 清理删除大目录后剩余源码区里的日志文件（.gitignore 已忽略 *.log）
$logs = @(Get-ChildItem -LiteralPath "." -Recurse -File -Filter "*.log" -ErrorAction SilentlyContinue)
foreach ($log in $logs) {
    $relative = $log.FullName.Substring((Get-Location).Path.Length + 1)
    Write-Host "  - $relative"
    Remove-Item -LiteralPath $log.FullName -Force
}

Write-Host "[KEEP] 项目源码骨架（src/、src-tauri/src/、tests/、docs/、scripts/、启动器与锁文件）"
Write-Host "[DONE] 清理完成，所有可再生产物已删除。"
Write-Host "[NEXT] 重新安装依赖用 安装依赖.bat；构建用 构建.bat（依赖缺失时也会自动调 install.ps1）。"
exit 0
