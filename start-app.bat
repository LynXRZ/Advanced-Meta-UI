@echo off
setlocal
cd /d "%~dp0"
set "EXE=target\release\advanced-meta-ui.exe"

if not exist "%EXE%" (
    echo Release executable not found. Building once with Cargo...
    cargo build --release
    if errorlevel 1 (
        echo Build failed.
        pause
        exit /b 1
    )
)

start "" "%EXE%"
