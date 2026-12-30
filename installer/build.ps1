# Builds lumap for Windows and wraps it two ways: a per-user installer
# (dist\lumap-Setup-<version>.exe) and a portable zip (dist\lumap-<version>-windows-x64.zip),
# each with a .sha256 file beside it. Both carry the bundled ffmpeg and hand-tracking models,
# the demo project, the manual and the licences.
#
#   installer\build.ps1 -Version 0.3.0            build everything
#   installer\build.ps1 -Version 0.3.0 -SkipBuild  reuse target\release\lumap.exe
[CmdletBinding()]
param(
    [string]$Version = "0.0.0",
    [switch]$SkipBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ($Version -notmatch '^\d+\.\d+\.\d+(?:[-.][0-9A-Za-z.-]+)?$') { throw "'$Version' is not a version." }

$root = Resolve-Path (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "..")
$dist = Join-Path $root "dist"
$payload = Join-Path $dist "lumap"
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Path $payload | Out-Null

if (-not $SkipBuild) {
    Write-Host "Building lumap $Version (release, spout, hands)"
    & cargo build --release -p lumap-app --features spout,hands --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed." }
}
$exe = Join-Path $root "target\release\lumap.exe"
if (-not (Test-Path $exe)) { throw "target\release\lumap.exe is missing." }
Copy-Item $exe $payload

$csc = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path $csc)) { throw "Built-in .NET Framework compiler not found at $csc." }
$bridgeExe = Join-Path $payload "lumap-kinect-bridge.exe"
$bridgeSources = Get-ChildItem -Path (Join-Path $root "tools\lumap-kinect-bridge") -Filter "*.cs" | Sort-Object Name | ForEach-Object { $_.FullName }
if (-not $bridgeSources -or $bridgeSources.Count -eq 0) { throw "No C# source files found in tools\lumap-kinect-bridge." }
& $csc /nologo /target:exe /platform:x64 /optimize+ "/out:$bridgeExe" $bridgeSources
if ($LASTEXITCODE -ne 0) { throw "Compiling lumap-kinect-bridge.exe failed." }
& $bridgeExe --self-test
if ($LASTEXITCODE -ne 0) { throw "lumap-kinect-bridge.exe --self-test failed (exit $LASTEXITCODE)." }

& (Join-Path $root "installer\fetch-ffmpeg.ps1") -Destination (Join-Path $payload "ffmpeg")
& (Join-Path $root "installer\fetch-models.ps1") -Destination (Join-Path $payload "models")
& (Join-Path $root "installer\fetch-python.ps1") -Destination (Join-Path $payload "python")

$assistantPayload = Join-Path $payload "assistant"
New-Item -ItemType Directory -Force -Path $assistantPayload | Out-Null
Copy-Item -Recurse -Force (Join-Path $root "python\lumap-assistant\lumap_assistant") $assistantPayload
Copy-Item -Force (Join-Path $root "python\lumap-assistant\ops.json") $assistantPayload
& (Join-Path $payload "python\python.exe") -m lumap_assistant --version
if ($LASTEXITCODE -ne 0) { throw "Bundled python -m lumap_assistant --version failed." }

New-Item -ItemType Directory -Path (Join-Path $payload "examples") | Out-Null
Copy-Item (Join-Path $root "examples\*.lumap.toml") (Join-Path $payload "examples")
# The Unity, Godot and TouchDesigner starter packs the Complete Game Kit guide (docs\developers\game-kit.md) points at.
foreach ($pack in @("unity-starter", "godot-starter", "touchdesigner-starter")) {
    Copy-Item -Recurse (Join-Path $root "examples\$pack") (Join-Path $payload "examples\$pack")
}
New-Item -ItemType Directory -Path (Join-Path $payload "docs") | Out-Null
# Every page of the user guide, in its folders, and the old pages that say where their text went.
# The plans, the changelog archive, the style guide and the pictures stay in the repository.
foreach ($section in (Get-ChildItem -Directory (Join-Path $root "docs") | Where-Object { $_.Name -notin @("images", "plans") })) {
    Copy-Item -Recurse $section.FullName (Join-Path $payload "docs")
}
Get-ChildItem (Join-Path $root "docs\*.md") |
    Where-Object { $_.Name -notin @("changelog-archive.md", "STYLE.md") } |
    Copy-Item -Destination (Join-Path $payload "docs")
# Bundle the generated HTML docs and their offline styles/scripts/images so Help works without internet.
$siteDir = Join-Path $root "site"
Copy-Item -Recurse -Force (Join-Path $siteDir "docs\*") (Join-Path $payload "docs")
foreach ($asset in @("docs.html", "styles.css", "docs.css", "app.js", "docs.js", "search.js", "terms.js", "terms.json", "favicon.svg")) {
    Copy-Item -Force (Join-Path $siteDir $asset) $payload
}
foreach ($assetDir in @("fonts", "images")) {
    Copy-Item -Recurse -Force (Join-Path $siteDir $assetDir) (Join-Path $payload $assetDir)
}
foreach ($file in @("README.md", "CHANGELOG.md", "LICENSE.md", "NOTICE.md")) {
    Copy-Item (Join-Path $root $file) $payload
}
# Third-party Rust crate copyright notices and licence texts for the Windows release build.
$thirdPartyLicences = Join-Path $payload "THIRD-PARTY-LICENCES.txt"
& cargo run --manifest-path (Join-Path $root "Cargo.toml") -p xtask --locked -- licences $thirdPartyLicences
if ($LASTEXITCODE -ne 0) { throw "Generating THIRD-PARTY-LICENCES.txt failed." }
# The embedded typeface's licence, at the place NOTICE.md links to.
New-Item -ItemType Directory -Path (Join-Path $payload "assets\fonts") | Out-Null
Copy-Item (Join-Path $root "assets\fonts\LICENSE-Inter.txt") (Join-Path $payload "assets\fonts")
# Out-of-the-box Blender 3D VJ loops displayed in Design -> Library.
$libraryAssets = Join-Path $root "assets\library"
if (Test-Path $libraryAssets) {
    New-Item -ItemType Directory -Force -Path (Join-Path $payload "assets\library") | Out-Null
    Copy-Item (Join-Path $libraryAssets "*") (Join-Path $payload "assets\library")
}

# The app finds the bundled ffmpeg beside itself; prove it before packaging.
$env:LUMAP_FFMPEG = $null
# A Windows GUI-subsystem executable does not make PowerShell wait or populate LASTEXITCODE
# when invoked with &, so explicitly wait for its headless validation process.
$demo = Join-Path $payload "examples\two-projector-demo.lumap.toml"
$validate = Start-Process -FilePath (Join-Path $payload "lumap.exe") -ArgumentList @("validate", "`"$demo`"") -Wait -PassThru
if ($validate.ExitCode -ne 0) { throw "The staged lumap.exe cannot validate the demo project (exit $($validate.ExitCode))." }

$iscc = @(
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue)
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 is not installed; get it from https://jrsoftware.org/isdl.php (winget install JRSoftware.InnoSetup)." }

& $iscc "/DAppVersion=$Version" "/DSource=$dist" "/O$dist" /Q (Join-Path $root "installer\lumap.iss")
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed." }

$zip = Join-Path $dist "lumap-$Version-windows-x64.zip"
Compress-Archive -Path (Join-Path $payload "*") -DestinationPath $zip

foreach ($file in @((Join-Path $dist "lumap-Setup-$Version.exe"), $zip)) {
    $hash = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$file.sha256", "$hash  $(Split-Path -Leaf $file)`n", [Text.Encoding]::ASCII)
    $mb = [math]::Round((Get-Item $file).Length / 1MB)
    Write-Host "Built $(Split-Path -Leaf $file) ($mb MB, $hash)"
}
