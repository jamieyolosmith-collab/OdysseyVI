@echo off
rem Installs OdysseyVI (no administrator needed). Run it from the extracted folder.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0installer\Install.ps1"
