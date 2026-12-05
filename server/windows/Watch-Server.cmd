@echo off
rem OdysseyVI multiplayer server: a window showing the server running in the background (OdysseyVI 1.1.3B48).
rem It shows the server's log as it's written: a "Running" line every 30 seconds, and who joins and leaves.
rem Closing this window does NOT stop the server (Uninstall-Server.cmd does).
setlocal
cd /d "%~dp0"
title OdysseyVI multiplayer server (live)
:again
cls
tasklist /fi "imagename eq odysseyvi-server.exe" | find /i "odysseyvi-server.exe" >nul
if errorlevel 1 (
  echo.
  echo  The OdysseyVI server is NOT running.
  echo  To start it: right-click Install-Server.cmd and choose "Run as administrator".
  echo  Checking again in 10 seconds...
  timeout /t 10 /nobreak >nul
  goto again
)
echo.
echo  The OdysseyVI server is running in the background (it keeps running if you close this window).
echo  Players connect to this machine's internet address on UDP 7788.
echo  ------------------------------------------------------------------------------------------
if not exist "server-log.txt" type nul > "server-log.txt"
powershell -NoProfile -Command "Get-Content -LiteralPath 'server-log.txt' -Tail 20 -Wait"
goto again
