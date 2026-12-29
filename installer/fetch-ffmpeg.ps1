# Fetches the ffmpeg the installer ships: one pinned BtbN LGPL shared build of the 8.1 branch,
# verified against a SHA-256 recorded here. Only ffmpeg.exe, ffprobe.exe, ffplay.exe (it plays a
# show's music), the DLLs they load and the licence text are kept. Nothing links against ffmpeg
# (lumap runs it as a separate process), so lumap keeps its own licence and the LGPL copy sits
# beside it with its licence and a note of where its source is.
#
# Moving to a newer build is a deliberate commit that changes $Url and $Sha256 together.
# Pin only the last build of a month: those are kept for two years, every other daily build is
# deleted after 14 days (the "Release Retention Policy" in the builds' README), which is how an
# earlier pin went missing. This one lasts until about the end of October 2028. The builds moved
# from github.com/BtbN/FFmpeg-Builds to the FFmpeg-Builds organisation in November 2026.
# The builds moved from github.com/BtbN/FFmpeg-Builds to the FFmpeg-Builds organisation in
# November 2026. Owner confirmation of that organisation move (from BtbN's own page) and whether
# to attach the pinned source tarball to lumap's own releases remain open.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Destination,
    # A folder where the zip is kept between runs, so a rebuild does not download it again.
    [string]$Cache = (Join-Path ([IO.Path]::GetTempPath()) "lumap-ffmpeg")
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Tag = "autobuild-2026-10-31-12-59"
$Build = "ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-shared-8.1"
$SourceCommit = "8dca1586f4"
$SourceUrl = "https://github.com/FFmpeg/FFmpeg/commit/$SourceCommit"
$ReleaseUrl = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/$Tag"
$Url = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/$Tag/$Build.zip"
$Sha256 = "5cef7bc48e513f3cee7c881e8b2999d835541edb1846c3e89443a67f8f8556ab"

New-Item -ItemType Directory -Force -Path $Cache | Out-Null
$zip = Join-Path $Cache "$Build.zip"

function Get-Hash([string]$Path) { (Get-FileHash -Algorithm SHA256 $Path).Hash.ToLowerInvariant() }

if (-not (Test-Path $zip) -or (Get-Hash $zip) -ne $Sha256) {
    Write-Host "Downloading $Url"
    $ProgressPreference = "SilentlyContinue"
    Invoke-WebRequest -Uri $Url -OutFile $zip -UseBasicParsing
}
$actual = Get-Hash $zip
if ($actual -ne $Sha256) {
    Remove-Item -Force $zip
    throw "ffmpeg download does not match the pinned SHA-256 (expected $Sha256, got $actual). Not shipping it."
}

$extracted = Join-Path $Cache "extracted"
if (Test-Path $extracted) { Remove-Item -Recurse -Force $extracted }
Expand-Archive -Path $zip -DestinationPath $extracted
$bin = Join-Path $extracted "$Build\bin"

if (Test-Path $Destination) { Remove-Item -Recurse -Force $Destination }
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
foreach ($name in @("ffmpeg.exe", "ffprobe.exe")) {
    $file = Join-Path $bin $name
    if (-not (Test-Path $file)) { throw "$name is missing from the ffmpeg build." }
    Copy-Item $file $Destination
}
# A build without ffplay still ships: video works, and the check before going live says that
# the music has no player.
$ffplay = Join-Path $bin "ffplay.exe"
if (Test-Path $ffplay) { Copy-Item $ffplay $Destination } else { Write-Warning "ffplay.exe is missing from the ffmpeg build: shows will have no music." }
Get-ChildItem (Join-Path $bin "*.dll") | Copy-Item -Destination $Destination
$license = Join-Path $extracted "$Build\LICENSE.txt"
if (-not (Test-Path $license) -or (Get-Item $license).Length -eq 0) {
    throw "LICENSE.txt is missing or empty in the ffmpeg build. Not shipping it without its licence."
}
$archiveLicenseHash = Get-Hash $license
$copiedLicense = Join-Path $Destination "LICENSE.txt"
Copy-Item $license $copiedLicense
if ((Get-Item $copiedLicense).Length -eq 0 -or (Get-Hash $copiedLicense) -ne $archiveLicenseHash) {
    throw "Copied ffmpeg LICENSE.txt is empty or does not match the archive hash."
}
@(
    "ffmpeg $Build",
    "Built by BtbN's https://github.com/FFmpeg-Builds/FFmpeg-Builds (LGPL build), release $Tag.",
    "Build release: $ReleaseUrl",
    "Downloaded from $Url",
    "SHA-256 of the archive: $Sha256",
    "SHA-256 of LICENSE.txt: $archiveLicenseHash",
    "Source: https://github.com/FFmpeg/FFmpeg and the build scripts in the repository above.",
    "Source commit: $SourceUrl",
    "Archive retention: month-end build (kept about two years, until end of October 2028).",
    "lumap runs these programs as separate processes and does not link against them."
) | Set-Content -Path (Join-Path $Destination "VERSION.txt") -Encoding ascii

# All of the output first: a pipeline that stops reading early ends the program before it
# sets the exit code, and strict mode then refuses to read it.
$said = & (Join-Path $Destination "ffmpeg.exe") -version 2>&1
if ($LASTEXITCODE -ne 0) { throw "The bundled ffmpeg does not run." }
Write-Host "Bundled $($said | Select-Object -First 1)"
