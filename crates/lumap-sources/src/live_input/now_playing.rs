//! Currently playing media session, real-time audio peak meter, and master speaker volume.
//!
//! On Windows, `WinRT` `GlobalSystemMediaTransportControlsSessionManager` provides track title,
//! artist, source app, playing/paused state, timeline position/duration, and optional album art,
//! while `CoreAudio` (`IAudioEndpointVolume` + `IAudioMeterInformation` via
//! `BCDE0395-E52F-467C-8E3D-C4579291692E`) provides master speaker volume, mute state, and real
//! output peak levels. A persistent hidden PowerShell stream updates peak levels at ~12.5 Hz and
//! media metadata every ~1 s while active, stopping after a 1-minute idle timeout. Other
//! systems use [`NoMedia`] until native backends exist, and [`FakeMedia`] serves unit/UI tests.

use super::awake::System;
use super::feed::{self, Heard, Line, Reader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Poll/stream idle timeout after no panel has asked.
const IDLE: Duration = Duration::from_mins(1);
/// Sleep between one-shot fallback queries or stream restart backoff.
pub const EVERY: Duration = Duration::from_secs(4);
/// Maximum wait for a single one-shot OS query subprocess.
const PATIENCE: Duration = Duration::from_secs(10);
/// The longest line read from the stream: one with a large cover in base64.
const MOST_LINE: usize = 32 * 1024 * 1024;
/// The stream prints twelve lines a second: silent for this long, it hangs.
const SILENCE: Duration = Duration::from_secs(45);

/// Decoded RGBA8 album artwork thumbnail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumArt {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Straight RGBA8 bytes (`width * height * 4`).
    pub rgba: Vec<u8>,
}

/// Active system media session track metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// Track title.
    pub title: String,
    /// Track artist or subtitle.
    pub artist: String,
    /// Human-readable source app name (`Spotify`, `Chrome`, `Edge`, ...).
    pub app: String,
    /// `true` while audio playback is actively playing.
    pub playing: bool,
    /// Reported timeline position in seconds when last sampled.
    pub position_s: f64,
    /// Reported total track duration in seconds (`0.0` when unknown/live stream).
    pub length_s: f64,
    /// Album artwork thumbnail when available and requested.
    pub art: Option<Arc<AlbumArt>>,
}

/// System master output volume and mute status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volume {
    /// Master scalar volume percentage `0..=100`.
    pub percent: u8,
    /// `true` when the default audio endpoint is muted.
    pub muted: bool,
}

/// Combined media + audio endpoint snapshot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaReading {
    /// Active or paused media track when a session exists.
    pub track: Option<Track>,
    /// System speaker volume and mute status.
    pub volume: Option<Volume>,
    /// Real-time default audio endpoint output peak level in `0.0..=1.0`.
    pub peak: f32,
    /// Elapsed wall clock seconds since `position_s` was read on the OS (set at read completion).
    pub sampled_at: Option<Instant>,
}

/// Reader interface mocked in tests.
pub trait MediaReader: Send + Sync {
    /// Queries media session metadata (`want_art` requests thumbnail bytes) and speaker volume.
    fn read(&self, want_art: bool) -> MediaReading;
}

/// Non-Windows stub returning empty media and volume.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoMedia;

impl MediaReader for NoMedia {
    fn read(&self, _want_art: bool) -> MediaReading {
        MediaReading::default()
    }
}

/// Controllable fake reader for deterministic unit and UI tests.
#[derive(Debug)]
pub struct FakeMedia(pub Mutex<MediaReading>);

impl FakeMedia {
    /// Creates a reader returning `reading`.
    #[must_use]
    pub fn new(reading: MediaReading) -> Self {
        Self(Mutex::new(reading))
    }

    /// Replaces the reading returned on future queries.
    pub fn set(&self, reading: MediaReading) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = reading;
        }
    }
}

impl MediaReader for FakeMedia {
    fn read(&self, want_art: bool) -> MediaReading {
        let mut r = self
            .0
            .lock()
            .map_or_else(|_| MediaReading::default(), |g| g.clone());
        if !want_art {
            if let Some(t) = &mut r.track {
                t.art = None;
            }
        }
        r
    }
}

/// Windows `WinRT` SMTC + `CoreAudio` reader via a hidden PowerShell subprocess.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsMedia;

const WINDOWS_PROBE_PREFIX: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Runtime.WindowsRuntime | Out-Null
try {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume {
    int _0(); int _1(); int _2(); int _3(); int _4(); int _5();
    int GetMasterVolumeLevelScalar(out float pfLevel);
    int _7(); int _8(); int _9(); int _10(); int _11();
    int GetMute([MarshalAs(UnmanagedType.Bool)] out bool pbMute);
}
[Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioMeterInformation {
    int GetPeakValue(out float pfPeak);
}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice {
    int Activate(ref Guid id, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object ppInterface);
}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator {
    int _0();
    int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice ppDevice);
}
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
public class LumapAudioProbe {
    static IMMDeviceEnumerator _en;
    static IMMDevice _dev;
    static IAudioEndpointVolume _ep;
    static IAudioMeterInformation _meter;
    static int _ticks;
    static void Release() {
        try { if (_meter != null) Marshal.ReleaseComObject(_meter); } catch {}
        try { if (_ep != null) Marshal.ReleaseComObject(_ep); } catch {}
        try { if (_dev != null) Marshal.ReleaseComObject(_dev); } catch {}
        try { if (_en != null) Marshal.ReleaseComObject(_en); } catch {}
        _meter = null; _ep = null; _dev = null; _en = null; _ticks = 0;
    }
    static void Ensure() {
        if (_ep != null && _meter != null && _ticks < 25) { _ticks++; return; }
        Release();
        _en = (IMMDeviceEnumerator)(new MMDeviceEnumerator());
        _en.GetDefaultAudioEndpoint(0, 1, out _dev);
        var gv = typeof(IAudioEndpointVolume).GUID;
        object ov; _dev.Activate(ref gv, 23, IntPtr.Zero, out ov);
        _ep = (IAudioEndpointVolume)ov;
        var gm = typeof(IAudioMeterInformation).GUID;
        object om; _dev.Activate(ref gm, 23, IntPtr.Zero, out om);
        _meter = (IAudioMeterInformation)om;
    }
    public static string Poll() {
        try {
            Ensure();
            float v = 0, pk = 0; bool m = false;
            _ep.GetMasterVolumeLevelScalar(out v);
            _ep.GetMute(out m);
            _meter.GetPeakValue(out pk);
            return string.Format(System.Globalization.CultureInfo.InvariantCulture, "{0:F3}|{1}|{2:F4}", v, m ? "1" : "0", pk);
        } catch {
            Release();
            throw;
        }
    }
}
'@
} catch {}
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
$asStream = [System.IO.WindowsRuntimeStreamExtensions].GetMethod('AsStreamForRead', [type[]]@([Windows.Storage.Streams.IInputStream]))
$null = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
function Await($op, [Type]$t) { $task = $asTask.MakeGenericMethod($t).Invoke($null, @($op)); $null = $task.Wait(3000); return ,$task.Result }
function B64([string]$s) { if ($null -eq $s) { $s = '' }; [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($s)) }
function ReadTrack([bool]$wantArt, [string]$lastKey) {
    $line = "NONE`t0`t0`t0`t`t`t`t"
    $key = ''
    try {
        $mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
        if ($null -ne $mgr) {
            $sessions = @($mgr.GetSessions())
            $s = $sessions | Where-Object { "$($_.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing' } | Select-Object -First 1
            if ($null -eq $s) { $s = $mgr.GetCurrentSession() }
            if ($null -ne $s) {
                $p = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
                $i = $s.GetPlaybackInfo(); $tl = $s.GetTimelineProperties()
                $key = "$($s.SourceAppUserModelId)|$($p.Title)|$($p.Artist)"
                $artCol = ''
                if ($wantArt) {
                    if ($key -eq $lastKey -and $lastKey -ne '') {
                        $artCol = 'KEEP'
                    } elseif ($null -ne $p.Thumbnail) {
                        $st = Await ($p.Thumbnail.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
                        $net = $asStream.Invoke($null, @($st))
                        $ms = New-Object System.IO.MemoryStream
                        $net.CopyTo($ms); $net.Dispose(); $st.Dispose()
                        $artCol = [Convert]::ToBase64String($ms.ToArray()); $ms.Dispose()
                    }
                }
                $pos = [string]::Format([System.Globalization.CultureInfo]::InvariantCulture, "{0:F2}", [double]$tl.Position.TotalSeconds)
                $len = [string]::Format([System.Globalization.CultureInfo]::InvariantCulture, "{0:F2}", [double]$tl.EndTime.TotalSeconds)
                $line = "HAS`t$($i.PlaybackStatus)`t$pos`t$len`t$(B64 $s.SourceAppUserModelId)`t$(B64 $p.Title)`t$(B64 $p.Artist)`t$artCol"
            }
        }
    } catch {}
    return @{ Line = $line; Key = $key }
}
"#;

const WINDOWS_STREAM_TAIL: &str = r#"
$wantArt = ($env:LUMAP_WANT_ART -eq '1')
$cached = @{ Line = "NONE`t0`t0`t0`t`t`t`t"; Key = '' }
$tick = 0
while ($true) {
    $volStr = 'NA|0|0.0000'
    try { $volStr = [LumapAudioProbe]::Poll() } catch {}
    if (($tick % 12) -eq 0) {
        # lumap was ended from outside: nobody is left to end this.
        if (-not (Get-Process -Id $env:LUMAP_PID -ErrorAction SilentlyContinue)) { break }
        $cached = ReadTrack $wantArt $cached.Key
    }
    [Console]::Out.WriteLine("$volStr`t$($cached.Line)")
    [Console]::Out.Flush()
    $tick++
    Start-Sleep -Milliseconds 80
}
"#;

const WINDOWS_ONCE_TAIL: &str = r#"
$wantArt = ($env:LUMAP_WANT_ART -eq '1')
$volStr = 'NA|0|0.0000'
try { $volStr = [LumapAudioProbe]::Poll() } catch {}
$tr = ReadTrack $wantArt ''
Write-Output "$volStr`t$($tr.Line)"
"#;

fn windows_script(streaming: bool) -> String {
    let tail = if streaming {
        WINDOWS_STREAM_TAIL
    } else {
        WINDOWS_ONCE_TAIL
    };
    format!("{WINDOWS_PROBE_PREFIX}{tail}")
}

fn powershell(script: &str, want_art: bool) -> std::process::Command {
    let mut command = super::background("powershell");
    command
        .env("LUMAP_WANT_ART", if want_art { "1" } else { "0" })
        .env("LUMAP_PID", std::process::id().to_string())
        .args(["-NoProfile", "-NonInteractive", "-Command", script]);
    command
}

fn run_windows_query(want_art: bool) -> Option<String> {
    let mut child = powershell(&windows_script(false), want_art)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(40));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    Some(text)
}

impl MediaReader for WindowsMedia {
    fn read(&self, want_art: bool) -> MediaReading {
        run_windows_query(want_art)
            .map(|t| parse_windows_output(&t))
            .unwrap_or_default()
    }
}

/// Decodes standard Base64 (ignoring ASCII whitespace).
#[must_use]
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        return Some(Vec::new());
    }
    if !clean.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

fn decode_utf8_b64(input: &str) -> String {
    decode_base64(input)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default()
}

/// Normalizes a Windows `SourceAppUserModelId` (`SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify`)
/// into a short friendly app name (`Spotify`, `Chrome`, `Edge`, ...).
#[must_use]
pub fn clean_app_name(raw: &str) -> String {
    let base = raw.split('!').next().unwrap_or("");
    let tail = base.rsplit(['\\', '/']).next().unwrap_or(base);
    let head = tail.split('_').next().unwrap_or(tail);
    let trimmed = head.trim_end_matches(".exe");
    match trimmed.to_ascii_lowercase().as_str() {
        "spotify" | "spotifyab.spotifymusic" => "Spotify".into(),
        "chrome" | "google.chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "yourphone" | "microsoft.yourphone" => "Phone Link".into(),
        "zunemusic" | "microsoft.zunemusic" => "Media Player".into(),
        _ => {
            let last = trimmed.rsplit('.').next().unwrap_or(trimmed).trim();
            if last.is_empty() {
                "Media".into()
            } else {
                last.to_string()
            }
        }
    }
}

/// Parses a single tab-delimited stdout line produced by the Windows media probe, preserving
/// `prev_track`'s decoded artwork when the thumbnail column is `"KEEP"`.
#[must_use]
pub fn parse_windows_line(raw: &str, prev_track: Option<&Track>) -> MediaReading {
    let line = raw
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim_end_matches(['\r', '\n']);
    let parts: Vec<&str> = line.split('\t').collect();
    if parts.is_empty() {
        return MediaReading::default();
    }
    let mut vol_fields = parts[0].split('|');
    let lvl = vol_fields.next().unwrap_or("");
    let mute = vol_fields.next().unwrap_or("0");
    let pk = vol_fields.next().unwrap_or("0");
    let volume = lvl.trim().parse::<f32>().ok().and_then(|v| {
        v.is_finite().then(|| Volume {
            percent: (v.clamp(0.0, 1.0) * 100.0).round() as u8,
            muted: mute.trim() == "1",
        })
    });
    let peak = pk
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|p| p.is_finite())
        .map_or(0.0, |p| p.clamp(0.0, 1.0));
    let track = if parts.get(1) == Some(&"HAS") && parts.len() >= 8 {
        let playing = parts[2].trim().eq_ignore_ascii_case("playing");
        let position_s = parts[3].trim().parse::<f64>().unwrap_or(0.0).max(0.0);
        let length_s = parts[4].trim().parse::<f64>().unwrap_or(0.0).max(0.0);
        let app = clean_app_name(&decode_utf8_b64(parts[5]));
        let title = decode_utf8_b64(parts[6]);
        let artist = decode_utf8_b64(parts[7]);
        let art = parts.get(8).and_then(|col| {
            let col = col.trim();
            if col == "KEEP" {
                return prev_track
                    .filter(|pt| pt.app == app && pt.title == title && pt.artist == artist)
                    .and_then(|pt| pt.art.clone());
            }
            let bytes = decode_base64(col).filter(|b| !b.is_empty())?;
            let img = image::load_from_memory(&bytes).ok()?;
            let rgba = img.thumbnail(96, 96).to_rgba8();
            Some(Arc::new(AlbumArt {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            }))
        });
        if title.is_empty() && artist.is_empty() {
            None
        } else {
            Some(Track {
                title,
                artist,
                app,
                playing,
                position_s,
                length_s,
                art,
            })
        }
    } else {
        None
    };
    MediaReading {
        track,
        volume,
        peak,
        sampled_at: Some(Instant::now()),
    }
}

/// Parses the tab-delimited stdout produced by the Windows media probe.
#[must_use]
pub fn parse_windows_output(raw: &str) -> MediaReading {
    parse_windows_line(raw, None)
}

/// Returns this operating system's reader.
#[must_use]
pub fn system() -> Arc<dyn MediaReader> {
    match System::current() {
        System::Windows => Arc::new(WindowsMedia),
        System::MacOs | System::Other => Arc::new(NoMedia),
    }
}

/// Stream of snapshots for one panel.
pub trait MediaFeed: Send {
    /// Latest snapshot `(generation, reading)` when newer than `since`.
    fn latest(&mut self, want_art: bool) -> Option<(u64, MediaReading)>;
}

/// Immediate synchronous feed for tests.
pub struct Direct(pub Arc<dyn MediaReader>, pub u64);

impl Direct {
    /// Wraps `reader`.
    #[must_use]
    pub fn new(reader: Arc<dyn MediaReader>) -> Self {
        Self(reader, 0)
    }
}

impl MediaFeed for Direct {
    fn latest(&mut self, want_art: bool) -> Option<(u64, MediaReading)> {
        self.1 += 1;
        Some((self.1, self.0.read(want_art)))
    }
}

struct Shared {
    reading: MediaReading,
    generation: u64,
    want_art: bool,
    last_asked: Instant,
    running: bool,
}

fn shared() -> &'static Mutex<Shared> {
    static STATE: OnceLock<Mutex<Shared>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(Shared {
            reading: MediaReading::default(),
            generation: 0,
            want_art: true,
            last_asked: Instant::now(),
            running: false,
        })
    })
}

fn finish_if_idle(started: &AtomicBool) -> bool {
    let mut g = shared()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if g.last_asked.elapsed() > IDLE {
        g.running = false;
        started.store(false, Ordering::Release);
        true
    } else {
        false
    }
}

/// Reads the stream for as long as a panel asks. A stream that stopped is started again
/// ([`feed::watch`]); when it is not back at once the song it named is forgotten, so no wall
/// shows one that may have ended hours ago as playing.
fn run_windows_stream(started: &AtomicBool) {
    let lock = || {
        shared()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let script = windows_script(true);
    let mut helper = feed::Program {
        thread: "lumap-now-playing-lines",
        most: MOST_LINE,
        make: || powershell(&script, lock().want_art),
    };
    feed::watch(
        &feed::Watched {
            reader: Reader::Music,
            silence: SILENCE,
            board: &feed::BOARD,
        },
        &mut helper,
        &feed::RealPace,
        &mut || !finish_if_idle(started),
        &mut |heard| {
            let mut g = lock();
            g.reading = match heard {
                Heard::Line(Line::Text(line)) => {
                    parse_windows_line(&line, g.reading.track.as_ref())
                }
                Heard::Line(Line::TooLong) => return,
                Heard::Lost => MediaReading::default(),
            };
            g.generation += 1;
        },
    );
}

fn start(reader: Arc<dyn MediaReader>) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("lumap-now-playing".into())
        .spawn(move || {
            if System::current() == System::Windows {
                run_windows_stream(&STARTED);
                return;
            }
            loop {
                let (want_art, idle) = {
                    let g = shared()
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    (g.want_art, g.last_asked.elapsed() > IDLE)
                };
                if idle && finish_if_idle(&STARTED) {
                    return;
                }
                let r = reader.read(want_art);
                {
                    let mut g = shared()
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    g.reading = r;
                    g.generation += 1;
                }
                std::thread::sleep(EVERY);
            }
        });
    if spawned.is_err() {
        STARTED.store(false, Ordering::Release);
        shared()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .running = false;
    }
}

/// Shared background OS reader stream.
#[derive(Default)]
pub struct SystemMediaFeed(u64);

impl MediaFeed for SystemMediaFeed {
    fn latest(&mut self, want_art: bool) -> Option<(u64, MediaReading)> {
        let need_start = {
            let mut g = shared()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            g.want_art |= want_art;
            g.last_asked = Instant::now();
            let s = !g.running;
            g.running = true;
            s
        };
        if need_start {
            start(system());
        }
        let g = shared()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (g.generation != self.0).then(|| {
            self.0 = g.generation;
            (g.generation, g.reading.clone())
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn b64_utf8(s: &str) -> String {
        const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let bytes = s.as_bytes();
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let b0 = c[0];
            let b1 = *c.get(1).unwrap_or(&0);
            let b2 = *c.get(2).unwrap_or(&0);
            out.push(TBL[(b0 >> 2) as usize] as char);
            out.push(TBL[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
            out.push(if c.len() > 1 {
                TBL[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char
            } else {
                '='
            });
            out.push(if c.len() > 2 {
                TBL[(b2 & 63) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    #[test]
    fn parser_reads_volume_peak_and_playing_session() {
        let app = b64_utf8("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify");
        let title = b64_utf8("Midnight City");
        let artist = b64_utf8("M83");
        let raw =
            format!("0.762|1|0.6250\tHAS\tPlaying\t42.50\t243.00\t{app}\t{title}\t{artist}\t\n");
        let r = parse_windows_output(&raw);
        assert_eq!(
            r.volume,
            Some(Volume {
                percent: 76,
                muted: true
            })
        );
        assert!((r.peak - 0.625).abs() < 1e-4);
        let t = r.track.unwrap();
        assert_eq!(t.title, "Midnight City");
        assert_eq!(t.artist, "M83");
        assert_eq!(t.app, "Spotify");
        assert!(t.playing);
        assert_eq!(t.position_s, 42.5);
        assert_eq!(t.length_s, 243.0);
        assert!(t.art.is_none());

        let prev = Track {
            art: Some(Arc::new(AlbumArt {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            })),
            ..t
        };
        let keep = parse_windows_line(
            &format!("0.800|0|0.3100\tHAS\tPlaying\t43.50\t243.00\t{app}\t{title}\t{artist}\tKEEP"),
            Some(&prev),
        );
        assert!(!keep.volume.unwrap().muted);
        assert!((keep.peak - 0.31).abs() < 1e-4);
        assert!(keep.track.unwrap().art.is_some());
    }

    #[test]
    fn parser_handles_idle_or_missing_output_cleanly() {
        let none = parse_windows_output("0.400|0\tNONE\t0\t0\t0\t\t\t\t");
        assert_eq!(
            none.volume,
            Some(Volume {
                percent: 40,
                muted: false
            })
        );
        assert_eq!(none.peak, 0.0);
        assert!(none.track.is_none());
        assert_eq!(clean_app_name("C:\\Program Files\\chrome.exe"), "Chrome");
        assert_eq!(clean_app_name(""), "Media");
        assert!(decode_base64("===").is_none());
    }

    #[test]
    fn windows_media_reader_matches_os_capabilities() {
        let sys = system();
        let mut fake = Direct::new(Arc::new(FakeMedia::new(MediaReading {
            track: Some(Track {
                title: "Song".into(),
                artist: "Artist".into(),
                app: "Spotify".into(),
                playing: true,
                position_s: 1.0,
                length_s: 10.0,
                art: Some(Arc::new(AlbumArt {
                    width: 1,
                    height: 1,
                    rgba: vec![255, 255, 255, 255],
                })),
            }),
            volume: Some(Volume {
                percent: 50,
                muted: false,
            }),
            peak: 0.42,
            sampled_at: None,
        })));
        assert!(fake.latest(false).unwrap().1.track.unwrap().art.is_none());
        let _ = NoMedia.read(true);
        let _ = sys.read(false);
    }
}
