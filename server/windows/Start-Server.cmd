@echo off
rem OdysseyVI multiplayer server: start it on this PC (OdysseyVI 1.1.3B47).
rem Double-click to run. The first time, Windows asks to let it through the firewall (UDP port 7788).
setlocal
cd /d "%~dp0"
title OdysseyVI multiplayer server
set "PORT=7788"
if not exist "%~dp0odysseyvi-server.exe" (
  echo odysseyvi-server.exe isn't in this folder.
  echo Extract the whole zip first ^(right-click it, Extract All^), then run Start-Server.cmd from the extracted folder.
  echo If it was there before, Windows Security may have removed it: see Protection history.
  pause
  exit /b 1
)
if not "%~1"=="" set "PORT=%~1"

netsh advfirewall firewall show rule name=OdysseyVI-Server >nul 2>&1
if errorlevel 1 (
  echo Letting the server through Windows Firewall ^(UDP %PORT%^). Windows will ask for permission...
  powershell -NoProfile -Command "Start-Process netsh -Verb RunAs -Wait -ArgumentList 'advfirewall firewall add rule name=OdysseyVI-Server dir=in action=allow protocol=UDP localport=%PORT%'"
)

echo.
echo  Give your friends one of these to put in the launcher (Trainer page, Multiplayer, Server):
echo.
echo  Playing on this PC too:          127.0.0.1
echo  Friends in your home:
for /f "tokens=2 delims=:" %%a in ('ipconfig ^| findstr /c:"IPv4"') do echo                                  %%a
echo  Friends anywhere else:
powershell -NoProfile -Command "try { '                                  ' + (Invoke-RestMethod -TimeoutSec 5 https://api.ipify.org) + '   (your router must forward UDP %PORT% to this PC)' } catch { '                                  (couldn''t look it up: search what is my IP)' }"
echo.
echo  Everyone types the same room code. Close this window to stop the server.
echo.
odysseyvi-server.exe --port %PORT% --log "%~dp0server-log.txt"
echo.
echo The server stopped.
pause
