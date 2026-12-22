# Proves an installer does what the website promises: installs for the current user without a
# prompt, puts lumap.exe, ffmpeg and hand models where the app looks, validates and renders the
# demo project with no ffmpeg on the PATH, registers the lumap command, opens a show on a
# double-click, refuses to install over a live show, and uninstalls cleanly, keeping the settings
# unless told otherwise. CI runs it on every push (build-windows) and before every release.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Installer,
    [string]$Zip = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$app = Join-Path $env:LOCALAPPDATA "Programs\lumap"
if (Test-Path $app) { Remove-Item -Recurse -Force $app }

# What opens .toml files on a double-click, or nothing.
function Get-TomlOwner { [Microsoft.Win32.Registry]::GetValue("HKEY_CLASSES_ROOT\.toml", "", $null) }

# What opened .toml files before: an editor already chosen for them must stay.
$tomlBefore = Get-TomlOwner

Write-Host "Installing $Installer"
$setup = Start-Process -FilePath $Installer -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/MERGETASKS=addtopath", "/LOG=$env:TEMP\lumap-setup.log" -Wait -PassThru
if ($setup.ExitCode -ne 0) {
    Get-Content "$env:TEMP\lumap-setup.log" -Tail 40
    throw "The installer exited with $($setup.ExitCode)."
}

foreach ($needed in @("lumap.exe", "LICENSE.md", "NOTICE.md", "THIRD-PARTY-LICENCES.txt", "models\LICENSE-APACHE.txt", "ffmpeg\ffmpeg.exe", "ffmpeg\ffprobe.exe", "ffmpeg\LICENSE.txt", "ffmpeg\VERSION.txt", "models\palm_detection_mediapipe_2023feb.onnx", "models\handpose_estimation_mediapipe_2023feb.onnx", "models\NOTICE.txt", "python\python.exe", "python\LICENSE.txt", "python\VERSION.txt", "assistant\lumap_assistant\__init__.py", "examples\two-projector-demo.lumap.toml", "assets\library\SOURCES.md", "assets\library\blender_aurora_portal.mp4", "docs\manual.md", "docs\get-started\window.md", "docs\rig\scan.md", "docs\reference\osc.md", "examples\unity-starter\LumapStage.cs", "examples\godot-starter\lumap_stage.gd", "examples\touchdesigner-starter\lumap_touchdesigner.py", "unins000.exe")) {
    if (-not (Test-Path (Join-Path $app $needed))) { throw "$needed was not installed." }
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
    foreach ($zipNeeded in @("lumap.exe", "LICENSE.md", "NOTICE.md", "THIRD-PARTY-LICENCES.txt")) {
        $entry = $archive.Entries | Where-Object { $_.FullName -eq $zipNeeded } | Select-Object -First 1
        if (-not $entry -or $entry.Length -le 0) {
            throw "$zipNeeded is missing or empty in portable zip $Zip."
        }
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
$validate = Start-Process -FilePath $exe -ArgumentList "validate `"$demo`"" -Wait -PassThru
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
$render = Start-Process -FilePath $exe -ArgumentList "render `"$demo`" --out `"$frames`" --size 320x180" -Wait -PassThru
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

# The parts below open lumap's window and, at the end, delete lumap's own settings, so they run
# only on CI's throwaway machines.
$throwaway = $env:GITHUB_ACTIONS -eq "true"
$prepare = Join-Path $PSScriptRoot "prepare-upgrade.ps1"

function Get-InstalledLumap {
    @(Get-CimInstance -ClassName Win32_Process -Filter "Name = 'lumap.exe'" |
            Where-Object { $_.ExecutablePath -and $_.ExecutablePath -eq $exe })
}

# What the installer finds: runs its preparation script until it answers $Expected.
function Assert-Prepare([int]$Expected, [string]$When) {
    $deadline = (Get-Date).AddSeconds(60)
    do {
        $look = Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -ArgumentList "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$prepare`"", "-InstallDirectory", "`"$app`"", "-Look" -Wait -PassThru
        if ($look.ExitCode -eq $Expected) { return }
        Start-Sleep -Seconds 1
    } while ((Get-Date) -lt $deadline)
    throw "The installer's look at the running lumap answered $($look.ExitCode) instead of $Expected $When."
}

if ($throwaway) {
    # The lumaps started here keep their settings apart and skip the welcome page.
    $env:LUMAP_CONFIG_DIR = Join-Path $env:TEMP "lumap-smoke-config"
    New-Item -ItemType Directory -Force -Path $env:LUMAP_CONFIG_DIR | Out-Null
    Set-Content -Path (Join-Path $env:LUMAP_CONFIG_DIR "settings.toml") -Value "skip_welcome = true`n" -Encoding ascii
    $show = Join-Path $env:TEMP "lumap smoke show.lumap.toml"
    Copy-Item $demo $show -Force

    $toml = Get-TomlOwner
    if ($tomlBefore) {
        if ($toml -ne $tomlBefore) { throw "The installer took .toml files away from $tomlBefore." }
        Write-Host "::warning::$tomlBefore already opens .toml files here, so the double-click was not tried."
        Start-Process -FilePath $exe -ArgumentList "`"$show`""
    } else {
        if ($toml -ne "lumap.project") { throw "A double-click on a show does not open lumap: .toml belongs to '$toml'." }
        # Starting a file starts what a double-click on it starts.
        Start-Process -FilePath $show
    }
    $deadline = (Get-Date).AddSeconds(60)
    while (@(Get-InstalledLumap).Count -eq 0 -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    $opened = @(Get-InstalledLumap)
    if ($opened.Count -ne 1) { throw "A double-click on a show started $($opened.Count) lumaps." }
    if ($opened[0].CommandLine -notlike "*$(Split-Path -Leaf $show)*") { throw "lumap was not given the show: $($opened[0].CommandLine)" }
    Write-Host "A double-click opened the show in lumap."

    # With nothing live the installer would ask; a look closes nothing.
    Assert-Prepare 11 "with lumap open and nothing live"
    if (@(Get-InstalledLumap).Count -ne 1) { throw "Looking at the running lumap closed it." }
    Get-InstalledLumap | ForEach-Object { & taskkill.exe /PID $_.ProcessId /T /F | Out-Null }
    Start-Sleep -Seconds 2

    # A live show: the installer refuses, and the show goes on.
    Start-Process -FilePath $exe -ArgumentList "show", "`"$show`""
    Assert-Prepare 10 "with a show live"
    $running = @(Get-InstalledLumap)[0].ProcessId
    $over = Start-Process -FilePath $Installer -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/LOG=$env:TEMP\lumap-setup-live.log" -Wait -PassThru
    if ($over.ExitCode -ne 7) {
        Get-Content "$env:TEMP\lumap-setup-live.log" -Tail 40
        throw "Installing over a live show exited with $($over.ExitCode) instead of refusing (7)."
    }
    if (@(Get-InstalledLumap | Where-Object { $_.ProcessId -eq $running }).Count -ne 1) { throw "The installer ended a live show." }
    & taskkill.exe /PID $running /T /F | Out-Null
    Start-Sleep -Seconds 2
    Write-Host "The installer refused to install over a live show."
    $env:LUMAP_CONFIG_DIR = $null
}

function Invoke-Uninstall([string[]]$More) {
    $remove = Start-Process -FilePath (Join-Path $app "unins000.exe") -ArgumentList (@("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART") + $More) -Wait -PassThru
    if ($remove.ExitCode -ne 0) { throw "The uninstaller exited with $($remove.ExitCode)." }
    # The uninstaller removes itself a moment after it exits.
    $deadline = (Get-Date).AddSeconds(30)
    while ((Test-Path $app) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    if (Test-Path $app) { throw "The install folder is still there after uninstalling: $app" }
}

$kept = @((Join-Path $env:APPDATA "lumap"), (Join-Path $env:LOCALAPPDATA "lumap"))
if ($throwaway) {
    foreach ($folder in $kept) {
        New-Item -ItemType Directory -Force -Path $folder | Out-Null
        Set-Content -Path (Join-Path $folder "smoke-test.txt") -Value "kept" -Encoding ascii
    }
}
Write-Host "Uninstalling"
Invoke-Uninstall @()
$tomlAfter = Get-TomlOwner
if ($tomlAfter -eq "lumap.project") { throw "Uninstalling left .toml files opening in lumap." }
if ($throwaway) {
    foreach ($folder in $kept) {
        if (-not (Test-Path (Join-Path $folder "smoke-test.txt"))) { throw "A quiet uninstall deleted $folder." }
    }
    # Again, this time deleting the settings: what the uninstaller's Delete them does.
    $again = Start-Process -FilePath $Installer -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait -PassThru
    if ($again.ExitCode -ne 0) { throw "Installing again exited with $($again.ExitCode)." }
    Invoke-Uninstall @("/deletesettings=1")
    foreach ($folder in $kept) {
        if (Test-Path $folder) { throw "Uninstalling with /deletesettings=1 left $folder." }
    }
    Write-Host "Uninstalling keeps the settings, and deletes them when told to."
}
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -like "*$app*") { throw "The install folder is still on the user PATH after uninstalling." }
Write-Host "Install, run and uninstall all passed."
