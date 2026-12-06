@echo off
rem OdysseyVI multiplayer server: start it in its console window whenever you log in, for a PC or rented
rem Windows server (OdysseyVI 1.1.3B48). Right-click this file and choose "Run as administrator".
rem The window shows everything the server does, live; closing it stops the server.
rem (To run it with no window, through reboots without logging in: Install-Server-Background.cmd instead.)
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
netsh advfirewall firewall delete rule name=OdysseyVI-Admin >nul 2>&1
netsh advfirewall firewall add rule name=OdysseyVI-Admin dir=in action=allow protocol=TCP localport=40120 >nul
rem A background server set up before (1.1.3B47) is stopped and removed: this one takes the port.
schtasks /end /tn "OdysseyVI Server" >nul 2>&1
schtasks /delete /tn "OdysseyVI Server" /f >nul 2>&1
schtasks /delete /tn "OdysseyVI Server Window" /f >nul 2>&1
taskkill /im odysseyvi-server.exe /f >nul 2>&1
schtasks /create /tn "OdysseyVI Server" /tr "\"%~dp0Start-Server.cmd\" %PORT%" /sc onlogon /ru "%USERDOMAIN%\%USERNAME%" /it /f >nul
if errorlevel 1 (
  echo Couldn't add the log-in task.
  pause
  exit /b 1
)
timeout /t 2 /nobreak >nul
start "" "%~dp0Start-Server.cmd" %PORT%
echo.
echo Done: the server is running in its own window now, and opens again whenever you log in.
echo On a rented server, disconnecting Remote Desktop (rather than signing out) keeps it running.
echo After the server machine restarts, log in once (Remote Desktop) and it starts again.
echo On a rented server, also allow UDP %PORT% and TCP 40120 in the hosting company's own firewall, if it has one.
echo Admin panel (OdzAdmin): http://THIS-SERVER'S-ADDRESS:40120 - the first time, use the PIN the server shows.
echo Uninstall-Server.cmd removes it.
pause
