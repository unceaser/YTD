@echo off
cargo build --release || (pause & exit /b 1)
echo.
echo Done: target\release\uvd.exe
start "" "target\release\uvd.exe"
