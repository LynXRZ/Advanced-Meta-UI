@echo off
setlocal
cd /d "%~dp0"

echo ========================================
echo  Building Advanced Meta UI (Release)...
echo ========================================
cargo build --release
if errorlevel 1 (
    echo.
    echo [ERROR] Release build failed.
    goto :done
)

set "SIGNTOOL=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\signtool.exe"
set "EXE=target\release\advanced-meta-ui.exe"

if exist "%SIGNTOOL%" (
    echo.
    echo ========================================
    echo  Signing %EXE%...
    echo ========================================
    "%SIGNTOOL%" sign /fd SHA256 /sha1 9ACCA8BB55D0E5230779B4E47C6207871A5A019E /tr http://timestamp.digicert.com /td SHA256 "%EXE%"
    if errorlevel 1 (
        echo.
        echo [WARNING] Signing failed, but release binary was built.
        goto :done
    )

    echo.
    echo ========================================
    echo  Verifying signature...
    echo ========================================
    "%SIGNTOOL%" verify /pa /v "%EXE%"
) else (
    echo.
    echo [INFO] signtool.exe not found; skipping code signing.
)

echo.
echo [SUCCESS] Built: %CD%\%EXE%

:done
echo.
pause
