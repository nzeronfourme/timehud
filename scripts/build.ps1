# Builds release artifacts into dist\:
#   TimeHUD-<version>-portable-x64.zip
#   TimeHUD-<version>-Setup.exe   (requires Inno Setup 6)
#
# Usage from the repository root: powershell -ExecutionPolicy Bypass -File scripts\build.ps1

param(
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path "Cargo.toml" -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
$exe = "target\release\timehud.exe"
$dist = "dist"

$vcvars = @(
    "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
    "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
    "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) | Where-Object { Test-Path $_ } | Select-Object -First 1

function Invoke-Cargo {
    param([string]$Arguments)
    if ($vcvars) {
        cmd /c "`"$vcvars`" >nul 2>&1 && cargo $Arguments"
    } else {
        cmd /c "cargo $Arguments"
    }
    if ($LASTEXITCODE -ne 0) { throw "cargo $Arguments failed with exit code $LASTEXITCODE" }
}

if (-not $SkipTests) {
    Write-Host "== tests ==" -ForegroundColor Cyan
    Invoke-Cargo "test"
}

Write-Host "== release build ==" -ForegroundColor Cyan
Invoke-Cargo "build --release"
if (-not (Test-Path $exe)) { throw "$exe was not produced" }

if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory -Path $dist | Out-Null

Write-Host "== portable package ==" -ForegroundColor Cyan
$stage = Join-Path $dist "portable"
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item $exe (Join-Path $stage "timehud.exe")
Copy-Item "README.md" $stage
Copy-Item "LICENSE" $stage
New-Item -ItemType File -Path (Join-Path $stage "timehud.portable") | Out-Null

$zip = Join-Path $dist "TimeHUD-$version-portable-x64.zip"
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal
Remove-Item $stage -Recurse -Force
Write-Host "  $zip" -ForegroundColor Green

Write-Host "== installer ==" -ForegroundColor Cyan
$iscc = @(
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1

if ($iscc) {
    & $iscc "installer\timehud.iss" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
    Get-ChildItem "$dist\TimeHUD-$version-Setup.exe" | ForEach-Object {
        Write-Host "  $($_.FullName) ($([Math]::Round($_.Length / 1MB, 2)) MB)" -ForegroundColor Green
    }
} else {
    Write-Warning "Inno Setup 6 not found - skipping the installer. Install it from https://jrsoftware.org/isdl.php"
}

Write-Host "== artifacts ==" -ForegroundColor Cyan
Get-ChildItem $dist -File | ForEach-Object {
    "{0,-42} {1,8:N2} MB" -f $_.Name, ($_.Length / 1MB)
}
