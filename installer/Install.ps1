# OdysseyVI installer: copies OdysseyVI to your user Programs folder (no administrator needed),
# adds Start menu and desktop shortcuts and an entry in Settings > Apps (for uninstalling),
# then starts it. Your settings, saves and caches are kept elsewhere and are never touched.
$ErrorActionPreference = 'Stop'
# This script is in the release's installer folder; the release is the folder above.
$here = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Host.UI.RawUI.WindowTitle = 'OdysseyVI setup'
if (-not (Test-Path (Join-Path $here 'OdysseyVI.exe'))) {
    Write-Host ''
    Write-Host 'OdysseyVI.exe is not next to this installer.' -ForegroundColor Red
    Write-Host 'Extract the whole zip first (right-click it > Extract All), then run Install.cmd from that folder.'
    Read-Host 'Press Enter to close'
    exit 1
}
$dest = Join-Path $env:LOCALAPPDATA 'Programs\OdysseyVI'
$version = (Get-Content (Join-Path $here 'bin\version.txt') -ErrorAction SilentlyContinue | Select-Object -First 1)
if (-not $version) { $version = '1.0' }
Write-Host "Installing OdysseyVI $version to $dest ..." -ForegroundColor Cyan
Get-Process -Name 'OdysseyVI','victory' -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "Closing $($_.ProcessName) ..."; $_.CloseMainWindow() | Out-Null; Start-Sleep 2
    if (-not $_.HasExited) { $_ | Stop-Process -Force }
}
New-Item -ItemType Directory -Force -Path $dest | Out-Null
if ((Resolve-Path $here).Path -ne (Resolve-Path $dest).Path) {
    robocopy $here $dest /E /R:3 /W:1 /NFL /NDL /NJH /NJS | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copying failed (robocopy $LASTEXITCODE)." }
}
$exe = Join-Path $dest 'OdysseyVI.exe'
$shell = New-Object -ComObject WScript.Shell
foreach ($folder in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
    $lnk = $shell.CreateShortcut((Join-Path $folder 'OdysseyVI.lnk'))
    $lnk.TargetPath = $exe
    $lnk.WorkingDirectory = $dest
    $lnk.IconLocation = "$exe,0"
    $lnk.Description = 'OdysseyVI launcher'
    $lnk.Save()
}
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OdysseyVI'
New-Item -Path $key -Force | Out-Null
$size = [int]((Get-ChildItem $dest -Recurse -File | Measure-Object Length -Sum).Sum / 1KB)
$values = @{
    DisplayName = 'OdysseyVI'; DisplayVersion = $version; Publisher = 'OdysseyVI'
    DisplayIcon = "$exe,0"; InstallLocation = $dest; EstimatedSize = $size
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$dest\installer\Uninstall.ps1`""
    NoModify = 1; NoRepair = 1
}
foreach ($k in $values.Keys) {
    $type = if ($values[$k] -is [int]) { 'DWord' } else { 'String' }
    New-ItemProperty -Path $key -Name $k -Value $values[$k] -PropertyType $type -Force | Out-Null
}
Write-Host 'Installed. Starting OdysseyVI ...' -ForegroundColor Green
Start-Process -FilePath $exe -WorkingDirectory $dest
Start-Sleep 2
