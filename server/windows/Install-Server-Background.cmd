@echo off
rem OdysseyVI multiplayer server in the background: running whenever Windows is, logged in or not, with no
rem window of its own (OdysseyVI 1.1.3B47). Right-click this file and choose "Run as administrator".
rem Watch-Server.cmd shows what it's doing (it opens whenever you log in).
rem (For the server in its own console window: Install-Server.cmd instead.)
setlocal
cd /d "%~dp0"
net session >nul 2>&1
if errorlevel 1 (
  echo This needs administrator rights: right-click Install-Server-Background.cmd and choose "Run as administrator".
  pause
  exit /b 1
)
if not exist "%~dp0odysseyvi-server.exe" (
  echo odysseyvi-server.exe isn't in this folder.
  echo Extract the whole zip first ^(right-click it, Extract All^), then run this from the extracted folder.
  echo If it was there before, Windows Security may have removed it: see Protection history.
  pause
  exit /b 1
)
set "PORT=7788"
if not "%~1"=="" set "PORT=%~1"
netsh advfirewall firewall delete rule name=OdysseyVI-Server >nul 2>&1
netsh advfirewall firewall add rule name=OdysseyVI-Server dir=in action=allow protocol=UDP localport=%PORT% >nul
netsh advfirewall firewall delete rule name=OdysseyVI-Admin >nul 2>&1
netsh advfirewall firewall add rule name=OdysseyVI-Admin dir=in action=allow protocol=TCP localport=40120 >nul
schtasks /end /tn "OdysseyVI Server" >nul 2>&1
schtasks /delete /tn "OdysseyVI Server" /f >nul 2>&1
taskkill /im odysseyvi-server.exe /f >nul 2>&1
schtasks /create /tn "OdysseyVI Server" /tr "\"%~dp0odysseyvi-server.exe\" --port %PORT% --log \"%~dp0server-log.txt\"" /sc onstart /ru SYSTEM /rl HIGHEST /f >nul
if errorlevel 1 (
  echo Couldn't add the start-up task.
  pause
  exit /b 1
)
timeout /t 2 /nobreak >nul
schtasks /run /tn "OdysseyVI Server" >nul
schtasks /create /tn "OdysseyVI Server Window" /tr "\"%~dp0Watch-Server.cmd\"" /sc onlogon /ru "%USERDOMAIN%\%USERNAME%" /it /f >nul 2>&1
echo.
echo Done: the server runs in the background now, and starts whenever Windows does.
echo Watch-Server.cmd shows it live (it opens whenever you log in; closing it doesn't stop the server).
echo On a rented server, also allow UDP %PORT% and TCP 40120 in the hosting company's own firewall, if it has one.
echo Admin panel (OdzAdmin): http://THIS-SERVER'S-ADDRESS:40120 - the first time, use the PIN the server shows.
echo Uninstall-Server.cmd removes it.
start "" "%~dp0Watch-Server.cmd"
pause
