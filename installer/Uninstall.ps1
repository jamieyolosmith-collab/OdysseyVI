# Removes OdysseyVI (the program, its shortcuts and its Settings > Apps entry).
# Your settings (%LOCALAPPDATA%\OdysseyVI), saves (%LOCALAPPDATA%\victory\data) and caches stay,
# unless you choose to remove them.
$dest = Join-Path $env:LOCALAPPDATA 'Programs\OdysseyVI'
$Host.UI.RawUI.WindowTitle = 'Uninstall OdysseyVI'
Get-Process -Name 'OdysseyVI','victory' -ErrorAction SilentlyContinue | Stop-Process -Force
foreach ($folder in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
    Remove-Item (Join-Path $folder 'OdysseyVI.lnk') -Force -ErrorAction SilentlyContinue
}
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OdysseyVI' -Recurse -Force -ErrorAction SilentlyContinue
$answer = Read-Host 'Also delete your OdysseyVI settings and shader caches? Saves are kept either way. (y/N)'
if ($answer -match '^[yY]') {
    Remove-Item (Join-Path $env:LOCALAPPDATA 'OdysseyVI') -Recurse -Force -ErrorAction SilentlyContinue
    Get-ChildItem (Join-Path $env:LOCALAPPDATA 'victory') -Directory -Filter 'cache*' -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
}
# The program folder goes last, from a separate process (this script lives in it).
Start-Process cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$dest`"" -WindowStyle Hidden
Write-Host 'OdysseyVI is uninstalled.' -ForegroundColor Green
Start-Sleep 2
