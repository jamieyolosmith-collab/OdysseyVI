@echo off
rem OdysseyVI multiplayer server: stop it starting with Windows (OdysseyVI 1.1.3B47). Run as administrator.
rem 1.1.3B48: the live window's log-in task goes too.
net session >nul 2>&1
if errorlevel 1 (
  echo This needs administrator rights: right-click Uninstall-Server.cmd and choose "Run as administrator".
  pause
  exit /b 1
)
schtasks /end /tn "OdysseyVI Server" >nul 2>&1
schtasks /delete /tn "OdysseyVI Server" /f >nul 2>&1
schtasks /delete /tn "OdysseyVI Server Window" /f >nul 2>&1
netsh advfirewall firewall delete rule name=OdysseyVI-Server >nul 2>&1
echo The OdysseyVI server is stopped and won't start with Windows any more.
pause
