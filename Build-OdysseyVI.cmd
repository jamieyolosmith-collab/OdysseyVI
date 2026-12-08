@echo off
rem OdysseyVI release build. Builds once on this PC and makes OdysseyVI-<version>.zip:
rem a ready-to-run program anyone can unzip and start (no Rust needed on their PC).
rem The engine is built for any AVX2 CPU (Intel 2013+, AMD Ryzen), not just this one.
setlocal
cd /d "%~dp0"
set "VERSION="
set /p VERSION=<VERSION.txt
if not defined VERSION goto :fail

if not exist Cargo.toml (
  echo This needs the whole OdysseyVI source folder. Extract the zip first ^(right-click it ^> Extract All^)
  echo and run Build-OdysseyVI.cmd from the extracted folder, not from inside the zip.
  echo ^(To just play, download the ready-made OdysseyVI zip from the GitHub Releases page instead.^)
  pause
  exit /b 1
)

where cargo >nul 2>&1
if errorlevel 1 (
  echo Rust was not found. Install rustup from https://rustup.rs and the Visual Studio Build Tools C++ workload, then run this again.
  exit /b 1
)

set "PROFILE=odyssey"
set "OUTDIR=odyssey"
set "FEATURES="
if /i "%~1"=="hud" set "FEATURES=--features diagnostics"
if /i "%~1"=="trainer" set "FEATURES=--features trainer"

echo.
echo === 1/4  Engine ===
echo Close the game and other big programs first: linking needs several GB of RAM.
cargo build --locked --profile %PROFILE% -p victory %FEATURES%
if not errorlevel 1 goto :launcher
cargo build --locked --profile %PROFILE% -p victory %FEATURES% > build-error.log 2>&1
echo Falling back to the plain release build ...
set "PROFILE=release"
set "OUTDIR=release"
cargo build --locked --release -p victory %FEATURES%
if errorlevel 1 goto :fail

:launcher
echo.
echo === 2/4  Launcher ===
pushd apps\odysseyvi-launcher\src-tauri
cargo build --release
if errorlevel 1 (
  popd
  goto :fail
)
popd

echo.
echo === 3/4  Assemble dist\OdysseyVI ===
if exist dist\OdysseyVI rmdir /s /q dist\OdysseyVI
mkdir dist\OdysseyVI\bin
copy /y target\%OUTDIR%\victory.exe dist\OdysseyVI\bin\victory.exe >nul
if errorlevel 1 goto :fail
rem OdysseyVI 1.1: the same engine with diagnostics, for "Record a performance timeline".
if not "%FEATURES%"=="" goto :nohud
echo Building the diagnostics engine (for performance timelines) ...
cargo build --locked --profile %PROFILE% -p victory --features diagnostics --target-dir target\hud
if errorlevel 1 (
  echo WARNING: no diagnostics engine in this build: timelines can't be recorded.
  goto :build_trainer
)
copy /y target\hud\%OUTDIR%\victory.exe dist\OdysseyVI\bin\victory-hud.exe >nul
:build_trainer
rem Ship the matching trainer in the default release and as a standalone asset.
echo Building the trainer engine ...
cargo build --locked --profile %PROFILE% -p victory --features trainer --target-dir target\trainer
if errorlevel 1 goto :fail
copy /y target\trainer\%OUTDIR%\victory.exe victory-trainer.exe >nul || goto :fail
copy /y victory-trainer.exe dist\OdysseyVI\bin\victory-trainer.exe >nul || goto :fail
copy /y VERSION.txt dist\OdysseyVI\bin\victory-trainer.version >nul || goto :fail
:nohud
ver >nul
copy /y apps\odysseyvi-launcher\src-tauri\target\release\odysseyvi-launcher.exe dist\OdysseyVI\OdysseyVI.exe >nul
if errorlevel 1 goto :fail
copy /y RELEASE-README.txt dist\OdysseyVI\README.txt >nul
mkdir dist\OdysseyVI\installer
copy /y installer\Install.ps1 dist\OdysseyVI\installer\ >nul
copy /y installer\Uninstall.ps1 dist\OdysseyVI\installer\ >nul
copy /y installer\Install.cmd dist\OdysseyVI\Install.cmd >nul
copy /y VERSION.txt dist\OdysseyVI\bin\version.txt >nul || goto :fail
echo %PROFILE% %FEATURES%> dist\OdysseyVI\bin\build.txt

rem Windows 10's own Direct3D 12 stops at shader model 6.5 and the engine's shaders are 6.6:
rem Microsoft's D3D12 Agility SDK runtime goes beside victory.exe (from nuget.org, checked and signed).
echo Fetching Microsoft's Direct3D 12 runtime for Windows 10 PCs ...
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\get-d3d12.ps1 -To "%CD%\dist\OdysseyVI\bin\D3D12"
if errorlevel 1 echo WARNING: could not fetch it: the release will not run on Windows 10 (Windows 11 is fine).

rem OdysseyVI 1.1: AMD's FidelityFX frame generation DLL (FSR 3), for the Frame generation switch.
echo Fetching AMD FidelityFX frame generation ...
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\get-fidelityfx.ps1 -To "%CD%\dist\OdysseyVI\bin\FidelityFX"
if errorlevel 1 echo WARNING: could not fetch it: Frame generation will stay off in this build.

rem OdysseyVI 1.1: the DLSS plugin, built against NVIDIA's public DLSS SDK, for RTX cards.
echo Building the DLSS plugin ...
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-dlss.ps1 -Out "%CD%\dist\OdysseyVI\bin"
if errorlevel 1 echo WARNING: the DLSS plugin did not build: DLSS will stay off in this build.

rem OdysseyVI 1.1.3B47: the multiplayer server, ready to run on Windows (its start and install scripts),
rem in the zip's Multiplayer-Server folder; the server alone beside the zip too, for the release.
echo Building the multiplayer server ...
cargo build --locked --release --manifest-path server\Cargo.toml
if errorlevel 1 goto :fail
mkdir dist\OdysseyVI\Multiplayer-Server
copy /y server\target\release\odysseyvi-server.exe dist\OdysseyVI\Multiplayer-Server\ >nul
copy /y server\windows\*.* dist\OdysseyVI\Multiplayer-Server\ >nul
rem 1.1.3B61: the server scripts' folder (an example and how they work).
xcopy /e /i /y /q server\windows\resources dist\OdysseyVI\Multiplayer-Server\resources >nul
if errorlevel 1 goto :fail
copy /y server\target\release\odysseyvi-server.exe odysseyvi-server.exe >nul

echo.
echo === 4/4  Zip ===
if exist OdysseyVI-%VERSION%.zip del /q OdysseyVI-%VERSION%.zip
rem 1.1.3B68: the zip is written by tar.exe, which separates entries with a forward slash as the zip
rem format requires. PowerShell's Compress-Archive writes them with a backslash, which the launcher's own
rem unpacking can leave as one oddly named file rather than folders, so the update copies nothing in.
tar.exe -a -c -f "OdysseyVI-%VERSION%.zip" -C dist OdysseyVI
if errorlevel 1 goto :fail

echo.
echo Done. Share OdysseyVI-%VERSION%.zip: extract it and run Install.cmd (or OdysseyVI.exe to run it from there).
echo (Or run dist\OdysseyVI\OdysseyVI.exe here.)
exit /b 0

:fail
echo.
echo BUILD FAILED. The first error is in build-error.log (if it was made). Scroll up too.
exit /b 1
