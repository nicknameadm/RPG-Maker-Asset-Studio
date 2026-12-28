@echo off
setlocal
title RPG Maker Workshop - Format

rem Format launcher: runs scripts\format.ps1 (prettier --write, or --check with -Check).
rem Keep this file pure ASCII with CRLF endings: cmd parses bytes using the console
rem code page, so non-ASCII text here would be garbled or break command parsing.

where powershell >nul 2>nul
if errorlevel 1 (
  echo   [ERROR] PowerShell was not found on this system.
  echo.
  pause
  exit /b 1
)

set "SCRIPT_DIR=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%scripts\format.ps1"
set "FORMAT_EXIT=%errorlevel%"

echo.
if not "%FORMAT_EXIT%"=="0" (
  echo   Format failed ^(code %FORMAT_EXIT%^).
  pause
  exit /b %FORMAT_EXIT%
)

echo   Format finished.
rem Success: exit automatically so the window closes by itself.
rem Failure: pause above so the error message stays visible.
exit /b 0
