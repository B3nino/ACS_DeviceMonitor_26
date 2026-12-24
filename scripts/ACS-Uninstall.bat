@echo off
setlocal
set "SCRIPT_DIR=%~dp0"
set "PS_SCRIPT=%SCRIPT_DIR%setup-windows.ps1"

if not exist "%PS_SCRIPT%" (
    set "PS_SCRIPT=%LOCALAPPDATA%\AutoConnectScreen\setup-windows.ps1"
)

if not exist "%PS_SCRIPT%" (
    echo [ERR] setup-windows.ps1 not found. Cannot run uninstaller.
    pause
    exit /b 1
)

net session >nul 2>&1
if %errorLevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath 'powershell.exe' -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"%PS_SCRIPT%\" -Uninstall %*' -Verb RunAs"
    exit /b 0
)

powershell -NoProfile -ExecutionPolicy Bypass -File "%PS_SCRIPT%" -Uninstall %*
endlocal
