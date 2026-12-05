@echo off
rem OdysseyVI multiplayer server: start it with Windows, for a PC or rented Windows server that stays on
rem (OdysseyVI 1.1.3B47). Right-click this file and choose "Run as administrator".
setlocal
cd /d "%~dp0"
net session >nul 2>&1
if errorlevel 1 (
  echo This needs administrator rights: right-click Install-Server.cmd and choose "Run as administrator".
  pause
  exit /b 1
)
set "PORT=7788"
if not "%~1"=="" set "PORT=%~1"
netsh advfirewall firewall delete rule name=OdysseyVI-Server >nul 2>&1
netsh advfirewall firewall add rule name=OdysseyVI-Server dir=in action=allow protocol=UDP localport=%PORT% >nul
schtasks /create /tn "OdysseyVI Server" /tr "\"%~dp0odysseyvi-server.exe\" --port %PORT% --log \"%~dp0server-log.txt\"" /sc onstart /ru SYSTEM /rl HIGHEST /f >nul
if errorlevel 1 (
  echo Couldn't add the start-up task.
  pause
  exit /b 1
)
schtasks /end /tn "OdysseyVI Server" >nul 2>&1
schtasks /run /tn "OdysseyVI Server" >nul
echo.
echo Done: the OdysseyVI server is running now, and starts whenever Windows does.
echo Who joins is written to server-log.txt here. Uninstall-Server.cmd removes it.
echo.
echo This machine's internet address (put it in the launcher, Trainer page, Multiplayer, Server):
powershell -NoProfile -Command "try { '   ' + (Invoke-RestMethod -TimeoutSec 5 https://api.ipify.org) } catch { '   (couldn''t look it up)' }"
echo On a rented server, also allow UDP %PORT% in the hosting company's own firewall, if it has one.
pause
