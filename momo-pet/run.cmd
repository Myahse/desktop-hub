@echo off
rem Build and start Momo. Loads the Visual Studio C++ build tools first (cargo cannot find
rem them on its own on this PC). Pass "release" to build the small optimized exe:  run.cmd release
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
cd /d "%~dp0"
if /i "%1"=="release" (
  cargo build --release && start "" "target\release\momo-pet.exe"
) else if /i "%1"=="build-release" (
  cargo build --release
) else if /i "%1"=="build" (
  cargo build
) else (
  cargo run
)
