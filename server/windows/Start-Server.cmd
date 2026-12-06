@echo off
rem OdysseyVI multiplayer server in a console window (OdysseyVI 1.1.3B47; 1.1.3B48: restarts by itself).
rem Double-click to run. The first time, Windows asks to let it through the firewall (UDP port 7788).
rem Everything the server does shows here, live. Close the window to stop the server.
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
rem 1.1.3B58: OdzAdmin, the web admin panel (TCP 40120).
netsh advfirewall firewall show rule name=OdysseyVI-Admin >nul 2>&1
if errorlevel 1 (
  echo Letting the admin panel OdzAdmin through Windows Firewall ^(TCP 40120^). Windows will ask for permission...
  powershell -NoProfile -Command "Start-Process netsh -Verb RunAs -Wait -ArgumentList 'advfirewall firewall add rule name=OdysseyVI-Admin dir=in action=allow protocol=TCP localport=40120'"
)

echo.
echo  It shows on everyone's server list in the launcher (Multiplayer page) within 20 seconds.
echo  Its name is in server-name.txt in this folder: change it there, then restart the server.
echo  If friends can't see it, they can add it by one of these addresses (Multiplayer, Add a server):
echo.
echo  Playing on this PC too:          127.0.0.1
echo  Friends in your home:
for /f "tokens=2 delims=:" %%a in ('ipconfig ^| findstr /c:"IPv4"') do echo                                  %%a
echo  Friends anywhere else:
powershell -NoProfile -Command "try { '                                  ' + (Invoke-RestMethod -TimeoutSec 5 https://api.ipify.org) + '   (at home, your router must forward UDP %PORT% to this PC)' } catch { '                                  (couldn''t look it up: search what is my IP)' }"
echo.
echo  Admin panel (OdzAdmin): http://localhost:40120 on this PC, or http://THIS-PC'S-ADDRESS:40120 from anywhere.
echo  The first time, it asks for the PIN shown below.
echo.
echo  Up to 32 players. Close this window to stop the server.
echo  ------------------------------------------------------------------------------------------
:run
odysseyvi-server.exe --port %PORT% --log "%~dp0server-log.txt"
echo.
echo  The server stopped. Starting it again in 10 seconds (close this window to stop it for good)...
echo  If it says the port is in use, another copy is running: Uninstall-Server.cmd stops the background one.
timeout /t 10 /nobreak >nul
goto run
