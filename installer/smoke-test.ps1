# Proves an installer does what the website promises: installs for the current user without a
# prompt, puts lumap.exe, ffmpeg and hand models where the app looks, validates and renders the
# demo project with no ffmpeg on the PATH, registers the lumap command, and uninstalls cleanly.
# CI runs it on every push (build-windows) and before every release.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [string]$Zip = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$app = Join-Path $env:LOCALAPPDATA "Programs\lumap"
if (Test-Path $app) { Remove-Item -Recurse -Force $app }

Write-Host "Installing $Installer"
$setup = Start-Process -FilePath $Installer -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/MERGETASKS=addtopath", "/LOG=$env:TEMP\lumap-setup.log" -Wait -PassThru
if ($setup.ExitCode -ne 0) {
    Get-Content "$env:TEMP\lumap-setup.log" -Tail 40
    throw "The installer exited with $($setup.ExitCode)."
}

foreach ($needed in @("lumap.exe", "lumap-kinect-bridge.exe", "LICENSE.md", "NOTICE.md", "THIRD-PARTY-LICENCES.txt", "assets\fonts\LICENSE-Inter.txt", "models\LICENSE-APACHE.txt", "ffmpeg\ffmpeg.exe", "ffmpeg\ffprobe.exe", "ffmpeg\LICENSE.txt", "ffmpeg\VERSION.txt", "models\palm_detection_mediapipe_2023feb.onnx", "models\handpose_estimation_mediapipe_2023feb.onnx", "models\NOTICE.txt", "python\python.exe", "python\LICENSE.txt", "python\VERSION.txt", "assistant\lumap_assistant\__init__.py", "examples\two-projector-demo.lumap.toml", "assets\library\SOURCES.md", "assets\library\blender_aurora_portal.mp4", "docs\manual.md", "docs\get-started\window.md", "docs\rig\scan.md", "docs\reference\osc.md", "examples\unity-starter\LumapStage.cs", "examples\godot-starter\lumap_stage.gd", "examples\touchdesigner-starter\lumap_touchdesigner.py", "unins000.exe")) {
    if (-not (Test-Path (Join-Path $app $needed))) { throw "$needed was not installed." }
}

foreach ($provenanceFile in @("ffmpeg\LICENSE.txt", "ffmpeg\VERSION.txt", "models\LICENSE-APACHE.txt", "models\NOTICE.txt", "python\LICENSE.txt", "python\VERSION.txt")) {
    $full = Join-Path $app $provenanceFile
    if ((Get-Item -LiteralPath $full).Length -le 0) {
        throw "$provenanceFile is empty."
    }
}
$ffmpegVersionText = Get-Content -LiteralPath (Join-Path $app "ffmpeg\VERSION.txt") -Raw
foreach ($marker in @("SHA-256 of the archive:", "SHA-256 of LICENSE.txt:", "Source:", "Source commit:", "Build release:", "Downloaded from ")) {
    if ($ffmpegVersionText -notmatch [regex]::Escape($marker)) {
        throw "ffmpeg\VERSION.txt is missing provenance line '$marker'."
    }
}
if ($ffmpegVersionText -notmatch 'SHA-256 of LICENSE\.txt:\s*([0-9a-f]{64})') {
    throw "ffmpeg\VERSION.txt has no valid 64-hex SHA-256 for LICENSE.txt."
}
$expectedFfmpegLicHash = $Matches[1]
$actualFfmpegLicHash = (Get-FileHash -Algorithm SHA256 (Join-Path $app "ffmpeg\LICENSE.txt")).Hash.ToLowerInvariant()
if ($actualFfmpegLicHash -ne $expectedFfmpegLicHash) {
    throw "Installed ffmpeg\LICENSE.txt SHA-256 ($actualFfmpegLicHash) does not match ffmpeg\VERSION.txt ($expectedFfmpegLicHash)."
}
$pythonVersionText = Get-Content -LiteralPath (Join-Path $app "python\VERSION.txt") -Raw
foreach ($marker in @("URL:", "SHA-256:", "Licence:")) {
    if ($pythonVersionText -notmatch [regex]::Escape($marker)) {
        throw "python\VERSION.txt is missing provenance line '$marker'."
    }
}

$installedLicences = Get-Content -LiteralPath (Join-Path $app "THIRD-PARTY-LICENCES.txt") -Raw
foreach ($crate in @("egui", "wgpu", "tract", "spout2")) {
    if ($installedLicences -notmatch [regex]::Escape($crate)) {
        throw "Installed THIRD-PARTY-LICENCES.txt does not name $crate."
    }
}

if ([string]::IsNullOrWhiteSpace($Zip)) {
    $installerDir = Split-Path -Parent (Resolve-Path $Installer)
    $zipItem = Get-ChildItem -Path $installerDir -Filter "lumap-*-windows-x64.zip" | Select-Object -First 1
    if (-not $zipItem) {
        throw "Portable zip (lumap-*-windows-x64.zip) was not found beside $Installer."
    }
    $Zip = $zipItem.FullName
}
if (-not (Test-Path $Zip)) { throw "Portable zip not found: $Zip" }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path $Zip).Path)
try {
    foreach ($zipNeeded in @(
        "lumap.exe",
        "lumap-kinect-bridge.exe",
        "LICENSE.md",
        "NOTICE.md",
        "THIRD-PARTY-LICENCES.txt",
        "assets\fonts\LICENSE-Inter.txt",
        "ffmpeg\ffmpeg.exe",
        "ffmpeg\ffprobe.exe",
        "ffmpeg\LICENSE.txt",
        "ffmpeg\VERSION.txt",
        "models\LICENSE-APACHE.txt",
        "models\NOTICE.txt",
        "python\LICENSE.txt",
        "python\VERSION.txt"
    )) {
        $needle = $zipNeeded.Replace('\', '/')
        $entry = $archive.Entries | Where-Object { $_.FullName.Replace('\', '/') -eq $needle } | Select-Object -First 1
        if (-not $entry -or $entry.Length -le 0) {
            throw "$zipNeeded is missing or empty in portable zip $Zip."
        }
    }
    $zipFfmpegVerEntry = $archive.Entries | Where-Object { $_.FullName.Replace('\', '/') -eq "ffmpeg/VERSION.txt" } | Select-Object -First 1
    $zipFfmpegLicEntry = $archive.Entries | Where-Object { $_.FullName.Replace('\', '/') -eq "ffmpeg/LICENSE.txt" } | Select-Object -First 1
    $vr = [System.IO.StreamReader]::new($zipFfmpegVerEntry.Open())
    try { $zipFfmpegVer = $vr.ReadToEnd() } finally { $vr.Dispose() }
    if ($zipFfmpegVer -notmatch 'SHA-256 of LICENSE\.txt:\s*([0-9a-f]{64})') {
        throw "Portable zip ffmpeg/VERSION.txt has no valid SHA-256 for LICENSE.txt."
    }
    $zipWantLicHash = $Matches[1]
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $licStream = $zipFfmpegLicEntry.Open()
    try {
        $zipGotLicHash = [BitConverter]::ToString($sha.ComputeHash($licStream)).Replace("-", "").ToLowerInvariant()
    } finally {
        $licStream.Dispose()
        $sha.Dispose()
    }
    if ($zipGotLicHash -ne $zipWantLicHash) {
        throw "Portable zip ffmpeg/LICENSE.txt SHA-256 ($zipGotLicHash) does not match ffmpeg/VERSION.txt ($zipWantLicHash)."
    }
    $licEntry = $archive.Entries | Where-Object { $_.FullName -eq "THIRD-PARTY-LICENCES.txt" } | Select-Object -First 1
    $reader = [System.IO.StreamReader]::new($licEntry.Open())
    try {
        $zipLicences = $reader.ReadToEnd()
    } finally {
        $reader.Dispose()
    }
    foreach ($crate in @("egui", "wgpu", "tract", "spout2")) {
        if ($zipLicences -notmatch [regex]::Escape($crate)) {
            throw "Portable zip THIRD-PARTY-LICENCES.txt does not name $crate."
        }
    }
} finally {
    $archive.Dispose()
}

# Verify Windows recognises the EXE's embedded icon (not the generic application icon).
$exe = Join-Path $app "lumap.exe"
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class LumapIconResource {
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    public static extern uint ExtractIconEx(string file, int index, IntPtr large, IntPtr small, uint count);
}
"@
if ([LumapIconResource]::ExtractIconEx($exe, -1, [IntPtr]::Zero, [IntPtr]::Zero, 0) -lt 1) {
    throw "lumap.exe has no embedded Windows icon resource."
}

# Start-menu actions must point at the installed executable with the correct launch flags.
$programs = [Environment]::GetFolderPath("Programs")
$shell = New-Object -ComObject WScript.Shell
$links = @(
    @{ File = "lumap.lnk"; Args = "" },
    @{ File = "lumap - New show.lnk"; Args = "--new-show" },
    @{ File = "lumap - Open show.lnk"; Args = "--open-show" },
    @{ File = "lumap - Check for updates.lnk"; Args = "--check-updates" }
)
foreach ($item in $links) {
    $link = Join-Path $programs $item.File
    if (-not (Test-Path $link)) { throw "Missing Start menu shortcut: $link" }
    $shortcut = $shell.CreateShortcut($link)
    if ($shortcut.Arguments -ne $item.Args) {
        throw "Shortcut $link arguments were '$($shortcut.Arguments)' instead of '$($item.Args)'."
    }
    if ($shortcut.TargetPath -ne $exe) {
        throw "Shortcut $link does not launch the installed app."
    }
}
Write-Host "Embedded app icon and Start menu shortcuts passed."

# The lumap command on the user's PATH (the registry value, since this shell predates it).
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$app*") { throw "The install folder was not added to the user PATH: $userPath" }

# A clean PATH: whatever the runner has must not be what makes video work.
$env:PATH = "$env:SystemRoot\system32;$env:SystemRoot"
$env:LUMAP_FFMPEG = $null
$exe = Join-Path $app "lumap.exe"
$demo = Join-Path $app "examples\two-projector-demo.lumap.toml"
$validate = Start-Process -FilePath $exe -ArgumentList @("validate", "`"$demo`"") -Wait -PassThru
if ($validate.ExitCode -ne 0) { throw "The installed lumap cannot validate the demo project (exit $($validate.ExitCode))." }

# A binary built with the test sandbox on keeps its settings in a throwaway folder: never ship it.
$versionOut = Join-Path $env:TEMP "lumap-smoke-version.txt"
$version = Start-Process -FilePath $exe -ArgumentList "--version" -Wait -PassThru -RedirectStandardOutput $versionOut
if ($version.ExitCode -ne 0) { throw "The installed lumap did not print its version (exit $($version.ExitCode))." }
$versionLine = Get-Content $versionOut -Raw
if ($versionLine -match 'test sandbox') { throw "The installed lumap was built with the test sandbox on: $versionLine" }
Write-Host "Installed $versionLine"

$frames = Join-Path $env:TEMP "lumap-smoke-frames"
if (Test-Path $frames) { Remove-Item -Recurse -Force $frames }
$render = Start-Process -FilePath $exe -ArgumentList @("render", "`"$demo`"", "--out", "`"$frames`"", "--size", "320x180") -Wait -PassThru
if ($render.ExitCode -ne 0) { throw "The installed lumap cannot render the demo project (exit $($render.ExitCode))." }
$pngs = @(Get-ChildItem $frames -Filter *.png)
if ($pngs.Count -lt 1) { throw "lumap render produced no PNG." }
Write-Host "Rendered $($pngs.Count) output(s) from the installed app."

# A pipeline ending in Select-Object -First can leave LASTEXITCODE unset and terminate
# the process early. Wait on the native process and inspect its exit code instead.
$ffmpegVersionFile = Join-Path $env:TEMP "lumap-smoke-ffmpeg-version.txt"
try {
    $ffmpeg = Start-Process -FilePath (Join-Path $app "ffmpeg\ffmpeg.exe") -ArgumentList "-version" -Wait -PassThru -RedirectStandardOutput $ffmpegVersionFile
    if ($ffmpeg.ExitCode -ne 0) { throw "The installed ffmpeg exited with $($ffmpeg.ExitCode)." }
    $versionLine = Get-Content $ffmpegVersionFile -TotalCount 1
    if (-not $versionLine -or $versionLine -notmatch '^ffmpeg version ') { throw "The installed ffmpeg did not return its version." }
    Write-Host "Installed $versionLine"
} finally {
    Remove-Item $ffmpegVersionFile -ErrorAction SilentlyContinue
}

$assistantOut = Join-Path $env:TEMP "lumap-smoke-assistant.txt"
try {
    $asst = Start-Process -FilePath (Join-Path $app "python\python.exe") -ArgumentList "-m", "lumap_assistant", "--version" -Wait -PassThru -RedirectStandardOutput $assistantOut
    if ($asst.ExitCode -ne 0) { throw "Bundled lumap_assistant exited with $($asst.ExitCode)." }
    $asstLine = Get-Content $assistantOut -TotalCount 1
    if (-not $asstLine -or $asstLine -notmatch 'lumap-assistant') { throw "Bundled lumap_assistant did not print version." }
    Write-Host "Installed $asstLine"
} finally {
    Remove-Item $assistantOut -ErrorAction SilentlyContinue
}

$bridgeOut = Join-Path $env:TEMP "lumap-smoke-bridge.txt"
try {
    $bridge = Start-Process -FilePath (Join-Path $app "lumap-kinect-bridge.exe") -ArgumentList "--self-test" -Wait -PassThru -RedirectStandardOutput $bridgeOut
    if ($bridge.ExitCode -ne 0) { throw "Installed lumap-kinect-bridge.exe --self-test exited with $($bridge.ExitCode)." }
    $bridgeLine = Get-Content $bridgeOut -TotalCount 1
    Write-Host "Installed $bridgeLine"
} finally {
    Remove-Item $bridgeOut -ErrorAction SilentlyContinue
}

Write-Host "Uninstalling"
$remove = Start-Process -FilePath (Join-Path $app "unins000.exe") -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait -PassThru
if ($remove.ExitCode -ne 0) { throw "The uninstaller exited with $($remove.ExitCode)." }
# The uninstaller removes itself a moment after it exits.
$deadline = (Get-Date).AddSeconds(30)
while ((Test-Path $app) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
if (Test-Path $app) { throw "The install folder is still there after uninstalling: $app" }
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -like "*$app*") { throw "The install folder is still on the user PATH after uninstalling." }
Write-Host "Install, run and uninstall all passed."
