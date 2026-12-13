# Builds the release executable and packages it into dist\ as a zip with a
# SHA-256 checksum. Run from the repository root:  powershell -File release\package.ps1
param([string]$Version = "0.1.0-preview")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$target = "x86_64-pc-windows-msvc"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path" }
cargo build --release --locked --target $target -p aum-widget-spike
if ($LASTEXITCODE -ne 0) { throw "build failed" }
$name = "AI-Usage-Monitor-$Version-win-x64"
$stage = Join-Path $root "dist\$name"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\$target\release\aum-widget-spike.exe" (Join-Path $stage "AI Usage Monitor.exe")
Copy-Item "release\README.txt" $stage
$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
"$hash  $name.zip" | Set-Content -Encoding ascii (Join-Path $root "dist\$name.zip.sha256")
Write-Output "Packaged $zip"
Write-Output "SHA-256 $hash"
