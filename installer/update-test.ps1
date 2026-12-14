# Proves the update path the app uses: installs the built installer into a temporary folder,
# runs it again the way lumap installs an update of itself (/relaunch=1) and checks that lumap
# opened again afterwards, then that a quiet update closes the lumap it reopened, then
# uninstalls. For CI's throwaway machines: it opens lumap's window briefly and changes the
# user's "Open with" offers while it runs.
#
# Every installer and the uninstaller write a log and get $Patience seconds. One that takes
# longer is ended and the test fails with the logs, lumap's own log and every program started
# since the test began, instead of hanging until the job runs out of time.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Installer,
    [int]$Patience = 120
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$started = Get-Date
$work = Join-Path ([IO.Path]::GetTempPath()) ("lumap-update-test-" + [guid]::NewGuid().ToString('N'))
$installDir = Join-Path $work 'app'
$prefix = $installDir + '\'
$logs = Join-Path $work 'logs'
New-Item -ItemType Directory -Force -Path $logs | Out-Null

# The reopened lumap keeps its settings in the work folder and skips the welcome screen.
$env:LUMAP_CONFIG_DIR = Join-Path $work 'config'
New-Item -ItemType Directory -Force -Path $env:LUMAP_CONFIG_DIR | Out-Null
Set-Content -Path (Join-Path $env:LUMAP_CONFIG_DIR 'settings.toml') -Value "skip_welcome = true`n" -Encoding ascii

function Get-Installed {
    @(Get-Process -Name lumap -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) })
}

# What was going on: every program started since the test began (the installers' own Setup
# programs, their PowerShell, lumap and its helpers) and the tail of every log.
function Show-Diagnostics([string]$Why) {
    Write-Host "::group::$Why"
    Write-Host '--- Programs started since the test began'
    Get-CimInstance -ClassName Win32_Process |
        Where-Object { $_.CreationDate -and $_.CreationDate -ge $started -and $_.ProcessId -ne $PID } |
        Sort-Object CreationDate |
        ForEach-Object {
            $line = if ($_.CommandLine) { $_.CommandLine } else { $_.Name }
            if ($line.Length -gt 300) { $line = $line.Substring(0, 300) + '...' }
            Write-Host ("{0:HH:mm:ss} pid {1} parent {2}: {3}" -f $_.CreationDate, $_.ProcessId, $_.ParentProcessId, $line)
        }
    foreach ($log in @(Get-ChildItem -Path $logs -Filter '*.log' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime)) {
        Write-Host "--- $($log.Name) (last 60 lines)"
        Get-Content -LiteralPath $log.FullName -Tail 60 | ForEach-Object { Write-Host $_ }
    }
    $lumapLogs = Join-Path $env:LOCALAPPDATA 'lumap\logs'
    foreach ($log in @(Get-ChildItem -Path $lumapLogs -File -ErrorAction SilentlyContinue |
                Where-Object { $_.LastWriteTime -ge $started } | Sort-Object LastWriteTime)) {
        Write-Host "--- lumap log $($log.Name) (last 40 lines)"
        Get-Content -LiteralPath $log.FullName -Tail 40 | ForEach-Object { Write-Host $_ }
    }
    Write-Host '::endgroup::'
}

# Ends a program and everything it started.
function Stop-Tree([int]$Id) {
    & taskkill.exe /PID $Id /T /F 2>&1 | Out-Null
}

# Waits for an installer or uninstaller alone (Start-Process -Wait would also wait for the
# lumap an update reopens), for $Patience seconds at most.
function Wait-Finished([Diagnostics.Process]$Process, [string]$Name) {
    if (-not $Process.WaitForExit($Patience * 1000)) {
        Show-Diagnostics "The $Name was still running after $Patience s"
        Stop-Tree $Process.Id
        throw "The $Name was still running after $Patience s; its log and every program started since the test began are above."
    }
    if ($Process.ExitCode -ne 0) {
        Show-Diagnostics "The $Name exited with $($Process.ExitCode)"
        throw "The $Name exited with $($Process.ExitCode)."
    }
}

function Invoke-Installer([string]$Name, [string[]]$Arguments) {
    $log = Join-Path $logs "$Name.log"
    $process = Start-Process -FilePath $Installer -ArgumentList ($Arguments + "/LOG=`"$log`"") -PassThru
    # Holding the handle from the start keeps the exit code readable.
    $null = $process.Handle
    Wait-Finished $process "$Name installer"
}

function Invoke-Uninstaller([string]$Name) {
    $uninstaller = Join-Path $installDir 'unins000.exe'
    $log = Join-Path $logs "$Name.log"
    $process = Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$log`"" -PassThru
    $null = $process.Handle
    Wait-Finished $process "$Name uninstaller"
}

try {
    Invoke-Installer 'first' @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=`"$installDir`"")
    if (-not (Test-Path (Join-Path $installDir 'lumap.exe'))) { throw 'lumap.exe was not installed.' }
    Start-Sleep -Seconds 3
    if (@(Get-Installed).Count -gt 0) { throw 'A silent install opened lumap; only an update should.' }
    Write-Host 'Installed.'

    Invoke-Installer 'update' @('/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', '/relaunch=1', "/DIR=`"$installDir`"")
    $deadline = (Get-Date).AddSeconds(30)
    while (@(Get-Installed).Count -eq 0 -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    if (@(Get-Installed).Count -eq 0) {
        Show-Diagnostics 'The update did not open lumap again'
        throw 'The update did not open lumap again.'
    }
    Write-Host 'The update installed and opened lumap again.'

    # An update must also be able to close the running copy it is replacing.
    Invoke-Installer 'quiet-update' @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', "/DIR=`"$installDir`"")
    Start-Sleep -Seconds 3
    if (@(Get-Installed).Count -gt 0) {
        Show-Diagnostics 'A quiet update left lumap running'
        throw 'A quiet update left lumap running.'
    }
    Write-Host 'A quiet update closed the running lumap and replaced it.'

    Invoke-Uninstaller 'uninstall'
    $deadline = (Get-Date).AddSeconds(30)
    while ((Test-Path (Join-Path $installDir 'lumap.exe')) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    if (Test-Path (Join-Path $installDir 'lumap.exe')) {
        Show-Diagnostics 'Uninstalling left lumap.exe behind'
        throw 'Uninstalling left lumap.exe behind.'
    }
    Write-Host 'Uninstalled cleanly.'
}
finally {
    Get-Installed | ForEach-Object { Stop-Tree $_.Id }
    if (Test-Path (Join-Path $installDir 'unins000.exe')) {
        try { Invoke-Uninstaller 'cleanup' } catch { Write-Warning "Cleaning up: $($_.Exception.Message)" }
    }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
