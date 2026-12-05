@echo off
rem OdysseyVI multiplayer server: start it with Windows, for a PC or rented Windows server that stays on
rem (OdysseyVI 1.1.3B47). Right-click this file and choose "Run as administrator".
rem 1.1.3B48: also a live window (Watch-Server.cmd) that opens whenever you log in, to see it's running.
setlocal
cd /d "%~dp0"
net session >nul 2>&1
if errorlevel 1 (
  echo This needs administrator rights: right-click Install-Server.cmd and choose "Run as administrator".
  pause
  exit /b 1
)
if not exist "%~dp0odysseyvi-server.exe" (
  echo odysseyvi-server.exe isn't in this folder.
  echo Extract the whole zip first ^(right-click it, Extract All^), then run Install-Server.cmd from the extracted folder.
  echo If it was there before, Windows Security may have removed it: see Protection history.
  pause
  exit /b 1
)
set "PORT=7788"
if not "%~1"=="" set "PORT=%~1"
netsh advfirewall firewall delete rule name=OdysseyVI-Server >nul 2>&1
netsh advfirewall firewall add rule name=OdysseyVI-Server dir=in action=allow protocol=UDP localport=%PORT% >nul
schtasks /end /tn "OdysseyVI Server" >nul 2>&1
schtasks /create /tn "OdysseyVI Server" /tr "\"%~dp0odysseyvi-server.exe\" --port %PORT% --log \"%~dp0server-log.txt\"" /sc onstart /ru SYSTEM /rl HIGHEST /f >nul
if errorlevel 1 (
  echo Couldn't add the start-up task.
  pause
  exit /b 1
)
rem Wait for the old server (if any) to let go of the port, then start the new one.
timeout /t 2 /nobreak >nul
schtasks /run /tn "OdysseyVI Server" >nul
rem The live window, whenever this user logs in (it only watches: the server runs either way).
schtasks /create /tn "OdysseyVI Server Window" /tr "\"%~dp0Watch-Server.cmd\"" /sc onlogon /ru "%USERDOMAIN%\%USERNAME%" /it /f >nul 2>&1
echo.
echo Done: the OdysseyVI server is running now, and starts whenever Windows does.
echo A live window (Watch-Server.cmd) opens whenever you log in; closing it doesn't stop the server.
echo Uninstall-Server.cmd removes it all.
echo.
echo This machine's internet address (put it in the launcher, Trainer page, Multiplayer, Server):
powershell -NoProfile -Command "try { '   ' + (Invoke-RestMethod -TimeoutSec 5 https://api.ipify.org) } catch { '   (couldn''t look it up)' }"
echo On a rented server, also allow UDP %PORT% in the hosting company's own firewall, if it has one.
start "" "%~dp0Watch-Server.cmd"
pause
