# Run by the installer before it replaces files: stops every program running from the folder
# being upgraded (lumap, and the ffmpeg and Python it brings), and only those. A development
# build running from a checkout, or a copy of the portable zip elsewhere, is never touched.
#
# Windows' Restart Manager, which the installer asks next when it is told to close
# applications, then finds nothing left to close. It is a black box that has been seen to wait
# without end, so this leaves it nothing to do.
[CmdletBinding()]
param([Parameter(Mandatory = $true)][string]$InstallDirectory)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

try {
    $installRoot = [IO.Path]::GetFullPath($InstallDirectory).TrimEnd('\')
    if (-not [IO.Directory]::Exists($installRoot)) { exit 0 }
    $prefix = $installRoot + '\'

    # The names of the programs the folder holds; a running one counts only when it was started
    # from this folder.
    $names = @(Get-ChildItem -LiteralPath $installRoot -Recurse -File -Filter '*.exe' -ErrorAction SilentlyContinue |
            ForEach-Object { $_.BaseName } | Sort-Object -Unique)
    if ($names.Count -eq 0) { exit 0 }

    function Get-Running {
        @(Get-Process -Name $names -ErrorAction SilentlyContinue | Where-Object {
                $exe = $_.Path
                $exe -and $exe.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
            })
    }

    # lumap is asked first, so it can keep what it was doing.
    $asked = @(Get-Running | Where-Object { $_.ProcessName -eq 'lumap' })
    foreach ($process in $asked) {
        try { if (-not $process.HasExited) { [void]$process.CloseMainWindow() } } catch { }
    }
    $waited = [Diagnostics.Stopwatch]::StartNew()
    while ($waited.ElapsedMilliseconds -lt 5000 -and @($asked | Where-Object { -not $_.HasExited }).Count -gt 0) {
        Start-Sleep -Milliseconds 200
    }

    # Then whatever still runs from the folder is ended, until it has been quiet for a moment: a
    # helper lumap started, or a lumap that started itself again while it closed, is ended too.
    # A program that just started may not show its path yet; the next look finds it.
    $waited.Restart()
    $quiet = 0
    while ($quiet -lt 3) {
        $running = @(Get-Running)
        if ($running.Count -eq 0) {
            $quiet++
        }
        else {
            $quiet = 0
            if ($waited.Elapsed.TotalSeconds -gt 30) {
                $left = ($running | ForEach-Object { $_.Path } | Sort-Object -Unique) -join ', '
                throw "Still running after 30 s: $left"
            }
            foreach ($process in $running) {
                try { $process.Kill() } catch { }
                try { [void]$process.WaitForExit(10000) } catch { }
            }
        }
        Start-Sleep -Milliseconds 300
    }
    exit 0
}
catch {
    Write-Error -ErrorAction Continue ("Could not prepare lumap for upgrade: " + $_.Exception.Message)
    exit 1
}
