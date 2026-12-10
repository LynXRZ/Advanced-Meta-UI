@echo off
setlocal
cd /d "%~dp0"
title Advanced Meta UI (Cargo Run)
cargo run --release
if errorlevel 1 (
    echo.
    echo Advanced Meta UI exited with an error.
    pause
)
