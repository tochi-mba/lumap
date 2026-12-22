# Run by the installer before it replaces files. It asks an open lumap to close, waits for it,
# then ends what else runs from the folder being upgraded (the ffmpeg and Python lumap brings,
# a lumap command with no window), and only that. A development build running from a checkout,
# or a copy of the portable zip elsewhere, is never touched.
#
# An open lumap window is never ended by force: lumap may be asking about unsaved work, and a
# live show must not go dark. lumap is asked over its hand-over port whether a show is live
# (crates/lumap-control/src/hand_over.rs, MAY_CLOSE), by the rule its own updater follows.
#
# With -Look nothing is closed; it only says what is running.
#
# Exit codes, read by lumap.iss:
#   0   nothing of lumap runs from the folder (any more): the files can be replaced
#   10  a show is live, or a projector window is open: nothing was closed
#   11  (-Look) lumap is running and nothing is live
#   12  lumap was asked to close and is still open, most likely with a question of its own
#   13  (-Look) lumap is running and cannot say whether a show is live (an older version, or
#       one still starting)
#   1   something went wrong
#
# Windows' Restart Manager, which the installer asks next when it is told to close
# applications, then finds nothing left to close. It is a black box that has been seen to wait
# without end, so this leaves it nothing to do.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$InstallDirectory,
    [switch]$Look,
    [int]$WaitSeconds = 60
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$ready = 0
$live = 10
$open = 11
$stillOpen = 12
$cannotSay = 13

# How long a lumap with no window may take to show one before it counts as a command
# (`lumap render`, say) rather than an editor starting.
$noWindowSeconds = 5

$question = 'may-lumap-close'

# The settings folder, where an open lumap keeps its lock and its hand-over file.
$settings = if ($env:LUMAP_CONFIG_DIR) { $env:LUMAP_CONFIG_DIR } else { Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'lumap' }

# What the open lumap says to $question: 'show-running', 'quiet', 'busy', or nothing when none
# answers. The first key proves it is lumap that listens; only then is the second one sent.
function Get-Answer {
    $file = Join-Path $settings 'lumap.hand-over'
    if (-not [IO.File]::Exists($file)) { return '' }
    $client = $null
    try {
        $parts = [IO.File]::ReadAllText($file).Trim() -split '\s+'
        if ($parts.Count -ne 3) { return '' }
        $client = New-Object Net.Sockets.TcpClient
        if (-not $client.ConnectAsync('127.0.0.1', [int]$parts[0]).Wait(2000)) { return '' }
        $stream = $client.GetStream()
        $stream.ReadTimeout = 3000
        $stream.WriteTimeout = 3000
        $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::ASCII)
        if ($reader.ReadLine() -cne "lumap-hand-over-1 $($parts[1])") { return '' }
        $bytes = [Text.Encoding]::ASCII.GetBytes("$($parts[2])`n$question`n")
        $stream.Write($bytes, 0, $bytes.Length)
        return [string]$reader.ReadLine()
    }
    catch {
        return ''
    }
    finally {
        if ($client) { $client.Close() }
    }
}

# True while an editor (or `lumap show`) runs: it holds the system's lock on lumap.lock.
function Test-EditorOpen {
    $file = Join-Path $settings 'lumap.lock'
    if (-not [IO.File]::Exists($file)) { return $false }
    $stream = $null
    try {
        $stream = [IO.File]::Open($file, 'Open', 'ReadWrite', 'ReadWrite,Delete')
        $stream.Lock(0, 1)
        $stream.Unlock(0, 1)
        return $false
    }
    catch {
        return $true
    }
    finally {
        if ($stream) { $stream.Close() }
    }
}

try {
    $installRoot = [IO.Path]::GetFullPath($InstallDirectory).TrimEnd('\')
    if (-not [IO.Directory]::Exists($installRoot)) { exit $ready }
    $prefix = $installRoot + '\'

    # The names of the programs the folder holds; a running one counts only when it was started
    # from this folder.
    $names = @(Get-ChildItem -LiteralPath $installRoot -Recurse -File -Filter '*.exe' -ErrorAction SilentlyContinue |
            ForEach-Object { $_.BaseName } | Sort-Object -Unique)
    if ($names.Count -eq 0) { exit $ready }

    function Get-Running {
        @(Get-Process -Name $names -ErrorAction SilentlyContinue | Where-Object {
                $exe = $_.Path
                $exe -and $exe.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
            })
    }

    function Get-Lumap {
        @(Get-Running | Where-Object { $_.ProcessName -eq 'lumap' })
    }

    if ($Look) {
        if (@(Get-Lumap).Count -eq 0) { exit $ready }
        switch -CaseSensitive (Get-Answer) {
            'show-running' { exit $live }
            'quiet' { exit $open }
            default { exit $cannotSay }
        }
    }

    # Each lumap window is asked to close once: a second close would answer lumap's own "The
    # show is running. Close again to stop it." for the person.
    $asked = @{}
    $noWindowSince = @{}
    $waited = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        $lumaps = @(Get-Lumap)
        if ($lumaps.Count -eq 0) { break }
        if ($waited.Elapsed.TotalSeconds -gt $WaitSeconds) { exit $stillOpen }
        if ((Get-Answer) -ceq 'show-running') { exit $live }
        foreach ($process in $lumaps) {
            try {
                $window = $process.MainWindowHandle
                if ($window -ne [IntPtr]::Zero) {
                    $noWindowSince.Remove($process.Id)
                    if (-not $asked.ContainsKey($window)) {
                        $asked[$window] = $true
                        [void]$process.CloseMainWindow()
                    }
                }
                elseif (Test-EditorOpen) {
                    # Starting, or closing and still writing its files: only waited for.
                    $noWindowSince.Remove($process.Id)
                }
                elseif (-not $noWindowSince.ContainsKey($process.Id)) {
                    $noWindowSince[$process.Id] = $waited.Elapsed.TotalSeconds
                }
                elseif ($waited.Elapsed.TotalSeconds - $noWindowSince[$process.Id] -gt $noWindowSeconds) {
                    # A command with no window cannot be asked.
                    $process.Kill()
                    [void]$process.WaitForExit(10000)
                }
            }
            catch { } # It ended while it was being looked at; the next look says.
        }
        Start-Sleep -Milliseconds 300
    }

    # Then the helpers it left are ended, until it has been quiet for a moment. A program that
    # just started may not show its path yet; the next look finds it. A lumap opened again
    # meanwhile is left open.
    $waited.Restart()
    $quiet = 0
    while ($quiet -lt 3) {
        $running = @(Get-Running)
        if (@($running | Where-Object { $_.ProcessName -eq 'lumap' }).Count -gt 0) { exit $stillOpen }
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
    exit $ready
}
catch {
    Write-Error -ErrorAction Continue ("Could not prepare lumap for upgrade: " + $_.Exception.Message)
    exit 1
}
