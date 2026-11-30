# OdysseyVI 1.1: fetches AMD's FidelityFX frame-generation DLL (FSR 3 frame interpolation) and its loader
# from AMD's own FidelityFX SDK v2.4.0 (GPUOpen-LibrariesAndSDKs/FidelityFX-SDK, Kits/FidelityFX/signedbin),
# with AMD's licence, into a FidelityFX folder beside victory.exe. Frame generation (VICTORY_FSR_FG) loads it
# from there (VICTORY_FSR_FG_DIR). AMD permits redistributing these binaries with its notice (saved beside
# them). Each file is checked against the SHA-256 of the v2.4.0 copy.
param(
    [string]$To = ''
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$dir = if ($To) { $To } else { Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..')).Path 'target\release\FidelityFX' }
# The v2.4.0 tag's commit, so the files can't change under the same name.
$base = 'https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX'
$files = @(
    @{ Name = 'amd_fidelityfx_framegeneration_dx12.dll'; Path = 'signedbin/amd_fidelityfx_framegeneration_dx12.dll'; Hash = 'E6843252F58B0341A0D80F6A20BC0D840643EE95BC48C22CAC08745344577BB6' },
    @{ Name = 'amd_fidelityfx_loader_dx12.dll'; Path = 'signedbin/amd_fidelityfx_loader_dx12.dll'; Hash = 'E2191D3C0828BE45EB8AFFD4E3EC0378F2293ADC345B772A7170EDCF3B021ECB' },
    @{ Name = 'LICENSE-AMD-FidelityFX.md'; Path = 'docs/license.md'; Hash = '' }
)
New-Item -ItemType Directory -Force $dir | Out-Null
Write-Host "AMD FidelityFX frame generation (SDK v2.4.0), from AMD's GitHub (about 30 MB):"
foreach ($f in $files) {
    $target = Join-Path $dir $f.Name
    if ($f.Hash -and (Test-Path $target) -and (Get-FileHash $target -Algorithm SHA256).Hash -eq $f.Hash) {
        Write-Host "  $($f.Name) is already there"
        continue
    }
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$($f.Path)" -OutFile $target
    if ($f.Hash) {
        $got = (Get-FileHash $target -Algorithm SHA256).Hash
        if ($got -ne $f.Hash) {
            Remove-Item $target -Force
            throw "$($f.Name): SHA-256 $got is not the v2.4.0 copy's"
        }
    }
    Write-Host "  $($f.Name)"
}
exit 0
