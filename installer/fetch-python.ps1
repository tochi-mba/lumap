# Fetches the embeddable Python runtime bundled beside lumap.exe for lumap-assistant.
# Pinned official CPython 3.12.8 Windows x64 embeddable zip verified against python.org's SPDX
# SHA-256 checksum. Zero third-party pip packages are required: lumap-assistant is pure stdlib.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Destination,
    [string]$Cache = (Join-Path ([IO.Path]::GetTempPath()) "lumap-python")
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Version = "3.12.8"
$Archive = "python-$Version-embed-amd64.zip"
$Url = "https://www.python.org/ftp/python/$Version/$Archive"
$Sha256 = "8d3f33be9eb810f23c102f08475af2854e50484b8e4e06275e937be61ce3d2fb"

New-Item -ItemType Directory -Force -Path $Cache | Out-Null
$zip = Join-Path $Cache $Archive

function Get-Hash([string]$Path) { (Get-FileHash -Algorithm SHA256 $Path).Hash.ToLowerInvariant() }

if (-not (Test-Path $zip) -or (Get-Hash $zip) -ne $Sha256) {
    Write-Host "Downloading $Url"
    $ProgressPreference = "SilentlyContinue"
    Invoke-WebRequest -Uri $Url -OutFile $zip -UseBasicParsing
}
$actual = Get-Hash $zip
if ($actual -ne $Sha256) {
    Remove-Item -Force $zip
    throw "Python embeddable download does not match the pinned SHA-256 (expected $Sha256, got $actual). Not shipping it."
}

if (Test-Path $Destination) { Remove-Item -Recurse -Force $Destination }
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
Expand-Archive -Path $zip -DestinationPath $Destination

# Add ..\assistant so `python -m lumap_assistant` resolves directly from {app}\python\python.exe.
$pth = Get-ChildItem $Destination -Filter "python*._pth" | Select-Object -First 1
if ($pth) {
    $lines = Get-Content $pth.FullName | ForEach-Object {
        if ($_ -match '^\s*#\s*import site\s*$') { "import site" } else { $_ }
    }
    if ($lines -notcontains "..\assistant") {
        $lines = @($lines) + "..\assistant"
    }
    $lines | Set-Content -Path $pth.FullName -Encoding ascii
}

# The archive's own LICENSE.txt is Python's full licence text and ships unchanged beside python.exe
# (NOTICE.md says so). Never overwrite it: where it came from goes in VERSION.txt instead.
if (-not (Test-Path (Join-Path $Destination "LICENSE.txt"))) {
    throw "The Python embeddable archive has no LICENSE.txt. Not shipping Python without its licence."
}

@(
    "python $Version embed-amd64",
    "URL: $Url",
    "SHA-256: $Sha256",
    "Licence: LICENSE.txt in this folder, from the archive unchanged (Python Software Foundation License Version 2, PSF-2.0; https://docs.python.org/3/license.html)",
    "Bundled to run lumap-assistant without requiring a system Python installation."
) | Set-Content -Path (Join-Path $Destination "VERSION.txt") -Encoding ascii

& (Join-Path $Destination "python.exe") --version 2>&1 | ForEach-Object { Write-Host "Bundled $_" }
if ($LASTEXITCODE -ne 0) { throw "The bundled Python runtime does not run." }
