@echo off
setlocal
title RPG Maker Workshop - Build

rem Build launcher: runs scripts\build.ps1 (deps self-heal + npm test + Tauri
rem single-file build + artifact check).
rem Keep this file pure ASCII with CRLF endings: cmd parses bytes using the console
rem code page, so non-ASCII text here would be garbled or break the command parsing.

where powershell >nul 2>nul
if errorlevel 1 (
  echo   [ERROR] PowerShell was not found on this system.
  echo.
  pause
  exit /b 1
)

set "SCRIPT_DIR=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%scripts\build.ps1"
set "BUILD_EXIT=%errorlevel%"

echo.
if not "%BUILD_EXIT%"=="0" (
  echo   Build failed ^(code %BUILD_EXIT%^).
  pause
  exit /b %BUILD_EXIT%
)

echo   Build finished. See output above for the artifact path.
rem Success: exit automatically so the window closes by itself.
rem Failure: pause above so the error message stays visible.
exit /b 0
