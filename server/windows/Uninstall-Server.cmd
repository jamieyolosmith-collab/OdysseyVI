@echo off
rem OdysseyVI multiplayer server: stop it and stop it starting by itself, either way it was installed
rem (OdysseyVI 1.1.3B47-B48). Right-click, Run as administrator.
net session >nul 2>&1
if errorlevel 1 (
  echo This needs administrator rights: right-click Uninstall-Server.cmd and choose "Run as administrator".
  pause
  exit /b 1
)
schtasks /end /tn "OdysseyVI Server" >nul 2>&1
schtasks /delete /tn "OdysseyVI Server" /f >nul 2>&1
schtasks /delete /tn "OdysseyVI Server Window" /f >nul 2>&1
taskkill /im odysseyvi-server.exe /f >nul 2>&1
netsh advfirewall firewall delete rule name=OdysseyVI-Server >nul 2>&1
netsh advfirewall firewall delete rule name=OdysseyVI-Admin >nul 2>&1
echo The OdysseyVI server is stopped and won't start by itself any more.
echo (Close its window too, if one is open: it would start it again.)
pause
