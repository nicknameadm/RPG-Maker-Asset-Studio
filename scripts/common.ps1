# common.ps1 — 构建脚本共享的环境、工具链与依赖预检

# 应用显示名与唯一发布产物路径（与 src-tauri/tauri.conf.json 的 mainBinaryName 保持一致）
$WorkshopAppName = "RPG Maker 资源工坊"
$WorkshopReleaseExe = "src-tauri\target\release\$WorkshopAppName.exe"

# 环境自愈：从 pwsh 7 的会话里被 npm 间接调用时，PSModulePath 继承的是 pwsh 7 的
# 模块路径，会让本脚本（Windows PowerShell 5.1）找不到内建 cmdlet；
# 重置为 5.1 自身的模块路径即可，不影响脚本其余逻辑。
function Initialize-WorkshopEnvironment {
    $env:PSModulePath = "$PSHOME\Modules"
}

# cargo 常装在 %USERPROFILE%\.cargo\bin；从资源管理器双击启动的脚本可能还没继承新 PATH。
function Initialize-ToolchainPath {
    if (Get-Command cargo -ErrorAction SilentlyContinue) { return }
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path -LiteralPath (Join-Path $cargoBin "cargo.exe")) {
        $env:Path = "$cargoBin;$env:Path"
    }
}

function Get-RequiredDependencyPaths {
    return @(
        "node_modules\typescript",
        "node_modules\vite",
        "node_modules\@solidjs\vite-plugin",
        "node_modules\@tauri-apps\cli",
        "node_modules\@tauri-apps\api",
        "node_modules\@tauri-apps\plugin-dialog",
        "node_modules\solid-js",
        "node_modules\prettier"
    )
}

# npm 依赖完整性判据：install.ps1 / build.ps1 / debug.ps1 / test.ps1 共用，避免多处漂移。
function Test-ProjectDependencies {
    foreach ($dep in Get-RequiredDependencyPaths) {
        if (-not (Test-Path -LiteralPath $dep)) { return $false }
    }
    return $true
}

function Get-MissingTools {
    $missing = @()
    foreach ($tool in @("node", "npm", "cargo", "rustc")) {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
            $missing += $tool
        }
    }
    return $missing
}
