# OdysseyVI 1.1: builds plugins\dlss\victory_dlss.cpp against NVIDIA's public DLSS SDK
# (github.com/NVIDIA/DLSS, fetched at a fixed commit: headers, the NGX library, and NVIDIA's signed
# nvngx_dlss.dll) and puts victory_dlss.dll, nvngx_dlss.dll and NVIDIA's licence into -Out.
# The launcher finds bin\victory_dlss.dll and turns DLSS on with it (Graphics > DLSS).
param([Parameter(Mandatory = $true)][string]$Out)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$sdk = Join-Path $root 'target\dlss-sdk'
$commit = '9981c6350dc58c0ce21f024fd65e31e851c31689'
if (-not (Test-Path (Join-Path $sdk 'include\nvsdk_ngx.h'))) {
    Write-Host "Fetching NVIDIA's DLSS SDK (about 100 MB) ..."
    if (Test-Path $sdk) { Remove-Item -Recurse -Force $sdk }
    git init -q $sdk
    git -C $sdk remote add origin https://github.com/NVIDIA/DLSS
    git -C $sdk sparse-checkout set --no-cone /include/ /lib/Windows_x86_64/ /LICENSE.txt
    git -C $sdk fetch -q --depth 1 origin $commit
    if ($LASTEXITCODE -ne 0) { throw 'could not fetch the DLSS SDK' }
    git -C $sdk checkout -q FETCH_HEAD
    if ($LASTEXITCODE -ne 0) { throw 'could not check out the DLSS SDK' }
}
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'no Visual C++ build tools' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
New-Item -ItemType Directory -Force $Out | Out-Null
$obj = Join-Path $env:TEMP 'victory_dlss.obj'
$src = Join-Path $root 'plugins\dlss\victory_dlss.cpp'
$dll = Join-Path $Out 'victory_dlss.dll'
$lib = Join-Path $sdk 'lib\Windows_x86_64\x64\nvsdk_ngx_s.lib'
$inc = Join-Path $sdk 'include'
$libs = 'd3d12.lib dxgi.lib advapi32.lib version.lib user32.lib ole32.lib shell32.lib shlwapi.lib setupapi.lib cfgmgr32.lib'
$cmd = "`"$vcvars`" >nul && cl /nologo /O2 /MT /EHsc /std:c++17 /LD /I`"$inc`" `"$src`" /Fo`"$obj`" /Fe`"$dll`" /link `"$lib`" $libs"
cmd /c $cmd
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $dll)) { throw 'the DLSS plugin did not build' }
Copy-Item -Force (Join-Path $sdk 'lib\Windows_x86_64\rel\nvngx_dlss.dll') $Out
Copy-Item -Force (Join-Path $sdk 'LICENSE.txt') (Join-Path $Out 'LICENSE-NVIDIA-DLSS.txt')
Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $Out 'victory_dlss.lib'), (Join-Path $Out 'victory_dlss.exp')
Write-Host "DLSS plugin built: $dll"
exit 0
