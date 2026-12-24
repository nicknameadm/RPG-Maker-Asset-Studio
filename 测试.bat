@echo off
setlocal
title RPG Maker Workshop - Test

rem Test launcher: runs scripts\test.ps1 (deps self-heal + Node boundary tests +
rem Rust unit tests).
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
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%scripts\test.ps1"
set "TEST_EXIT=%errorlevel%"

echo.
if not "%TEST_EXIT%"=="0" (
  echo   Tests failed ^(code %TEST_EXIT%^).
  pause
  exit /b %TEST_EXIT%
)

echo   All tests passed.
rem Success: exit automatically so the window closes by itself.
rem Failure: pause above so the error message stays visible.
exit /b 0
