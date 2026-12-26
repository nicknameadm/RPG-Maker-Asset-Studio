@echo off
setlocal
title RPG Maker Workshop - Install Dependencies

rem Install launcher: runs scripts\install.ps1 (toolchain check + npm ci + cargo fetch).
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
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%scripts\install.ps1"
set "INSTALL_EXIT=%errorlevel%"

echo.
if not "%INSTALL_EXIT%"=="0" (
  echo   Dependency installation failed ^(code %INSTALL_EXIT%^).
  pause
  exit /b %INSTALL_EXIT%
)

echo   Dependencies are ready.
rem Success: exit automatically so the window closes by itself.
rem Failure: pause above so the error message stays visible.
exit /b 0
