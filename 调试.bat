@echo off
setlocal
title RPG Maker Workshop - Debug

rem Debug launcher: runs scripts\debug.ps1 (deps self-heal + tauri dev).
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
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%scripts\debug.ps1"
set "DEBUG_EXIT=%errorlevel%"

echo.
if not "%DEBUG_EXIT%"=="0" (
  echo   Debug session failed ^(code %DEBUG_EXIT%^).
  pause
  exit /b %DEBUG_EXIT%
)

echo   Debug session ended.
rem Success: exit automatically so the window closes by itself.
rem Failure: pause above so the error message stays visible.
exit /b 0
