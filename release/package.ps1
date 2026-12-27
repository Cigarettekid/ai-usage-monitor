# Builds the widget and stores it as a new release under release\v<version>[-<label>]\.
# The version comes from [workspace.package] in Cargo.toml (bump it for each release);
# -Label adds a pre-release name such as "preview" or "beta.1".
# An existing release folder is never overwritten unless -Force is given.
#
#   powershell -File release\package.ps1                  -> release\v1.0.0\
#   powershell -File release\package.ps1 -Label preview   -> release\v0.1.0-preview\
#
# It also copies the new app to "AI Usage Monitor.exe" in the project folder.
#
# Each folder holds the zip to share, its SHA-256 file, and the unzipped app.
# Release binaries stay out of Git; release\RELEASES.md (tracked) lists them.
# The script does not create Git tags; tag the commit after owner approval.
param([string]$Label = "", [switch]$Force)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargoToml = Get-Content -Raw (Join-Path $root "Cargo.toml")
if ($cargoToml -notmatch '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') { throw "no workspace version in Cargo.toml" }
$version = $Matches[1]
$tag = "v$version"
if ($Label) { $tag = "$tag-$Label" }
$dir = Join-Path $root "release\$tag"
if ((Test-Path $dir) -and -not $Force) {
    throw "release\$tag already exists. Bump the version in Cargo.toml (or use another -Label); -Force replaces it."
}

# The project-folder exe is replaced at the end; stop now if it is running.
$rootExe = Join-Path $root "AI Usage Monitor.exe"
if (Get-Process | Where-Object { $_.Path -eq $rootExe }) {
    throw "AI Usage Monitor.exe in the project folder is running. Quit it from the tray icon, then run this again."
}

$commit = (git rev-parse --short HEAD).Trim()
if (git status --porcelain --untracked-files=no) { $commit = "$commit-dirty"; Write-Warning "Uncommitted changes: the build is marked $commit." }

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path" }
$target = "x86_64-pc-windows-msvc"
$env:AUM_RELEASE_LABEL = $Label
# A separate build folder, so a widget running from target\ never blocks packaging.
cargo build --release --locked --target $target --target-dir target\package -p aum-widget-spike
if ($LASTEXITCODE -ne 0) { throw "build failed" }

if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
$name = "AI-Usage-Monitor-$($tag.Substring(1))-win-x64"
$stage = Join-Path $dir $name
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\package\$target\release\aum-widget-spike.exe" (Join-Path $stage "AI Usage Monitor.exe")
Copy-Item "release\README.txt" $stage
Copy-Item "release\Remove AI Usage Monitor.cmd" $stage
$zip = Join-Path $dir "$name.zip"
Compress-Archive -Path $stage -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
"$hash  $name.zip" | Set-Content -Encoding ascii "$zip.sha256"

Copy-Item -Force (Join-Path $stage "AI Usage Monitor.exe") $rootExe

$index = Join-Path $root "release\RELEASES.md"
$date = Get-Date -Format "yyyy-MM-dd"
$row = "| $tag | $date | $commit | ``$hash`` |"
$lines = @(Get-Content $index) | Where-Object { $_ -notmatch "^\| $([regex]::Escape($tag)) \|" }
[IO.File]::WriteAllLines($index, [string[]](@($lines) + $row))  # UTF-8 without BOM

Write-Output "Release $tag -> $dir"
Write-Output "Project folder: $rootExe updated to $tag"
Write-Output "Share: $zip"
Write-Output "SHA-256 $hash"
Write-Output "Next: review, then tag the commit: git tag -a $tag -m ""AI Usage Monitor $tag"""
