//! Windows screen/window capture backend using bundled `ffmpeg` (`gfxcapture`) and a
//! `PowerShell` `EnumWindows` / `EnumDisplayMonitors` helper whose process exits with lumap.
//!
//! Window titles are held in memory only for the picker UI and are never logged, persisted,
//! or included in error messages.

use super::types::{
    filters_have_gfxcapture, gfxcapture_args, parse_catalog_json, CaptureRequest, ScreenBackend,
    ScreenCatalog, ScreenStream, ScreenTarget, ERR_NO_GFXCAPTURE, ERR_PID_MISMATCH,
    ERR_POWERSHELL_BLOCKED, ERR_WIN10_2004,
};
use crate::video::Tools;
use crate::{Frame, SourceError};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

const START_TIMEOUT: Duration = Duration::from_secs(10);
const THUMB_TIMEOUT: Duration = Duration::from_secs(3);
const LOG_LINES: usize = 12;
const MAX_DIM_PIXELS: u64 = 7680 * 4320;

const POWERSHELL_LIST_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop';
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class LumapScreenList {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int left, top, right, bottom; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    public struct MONITORINFOEX {
        public int cbSize;
        public RECT rcMonitor;
        public RECT rcWork;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string szDevice;
    }

    delegate bool MonitorEnumProc(IntPtr hMonitor, IntPtr hdcMonitor, ref RECT lprcMonitor, IntPtr dwData);
    delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr hdc, IntPtr lprcClip, MonitorEnumProc lpfnEnum, IntPtr dwData);
    [DllImport("user32.dll", CharSet = CharSet.Auto)] static extern bool GetMonitorInfo(IntPtr hMonitor, ref MONITORINFOEX lpmi);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextLength(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr hWnd, int nIndex);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint dwFlags);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int dwAttribute, out int pvAttribute, int cbAttribute);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int dwAttribute, out RECT pvAttribute, int cbAttribute);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool QueryFullProcessImageName(IntPtr hProcess, int flags, StringBuilder exeName, ref int size);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr hObject);

    public static volatile bool Ended = false;
    public static readonly ManualResetEvent Wake = new ManualResetEvent(false);

    public static void StartStdinReader() {
        var t = new Thread(() => {
            string line;
            while ((line = Console.In.ReadLine()) != null) {
                var p = line.Trim().Split(' ');
                long hwndVal;
                if (p.Length >= 2 && p[0] == "R" && long.TryParse(p[1], out hwndVal)) {
                    ShowWindow((IntPtr)hwndVal, 9);
                    SetForegroundWindow((IntPtr)hwndVal);
                }
            }
            Ended = true;
            Wake.Set();
        });
        t.IsBackground = true;
        t.Start();
    }

    static string JsonStr(string value) {
        if (string.IsNullOrEmpty(value)) return "\"\"";
        var sb = new StringBuilder(value.Length + 8);
        sb.Append('"');
        foreach (char c in value) {
            if (c == '\\') sb.Append("\\\\");
            else if (c == '"') sb.Append("\\\"");
            else if (c == '\n') sb.Append("\\n");
            else if (c == '\r') sb.Append("\\r");
            else if (c == '\t') sb.Append("\\t");
            else if (c < 32) sb.AppendFormat("\\u{0:x4}", (int)c);
            else sb.Append(c);
        }
        sb.Append('"');
        return sb.ToString();
    }

    static void AppInfo(uint pid, out string app, out bool admin) {
        admin = false;
        app = "";
        IntPtr hp = OpenProcess(0x1000u, false, pid);
        if (hp != IntPtr.Zero) {
            try {
                var sb = new StringBuilder(512);
                int sz = sb.Capacity;
                if (QueryFullProcessImageName(hp, 0, sb, ref sz)) {
                    app = Path.GetFileName(sb.ToString());
                }
            } finally { CloseHandle(hp); }
            return;
        }
        if (Marshal.GetLastWin32Error() == 5) admin = true;
        try {
            var proc = Process.GetProcessById((int)pid);
            if (!string.IsNullOrEmpty(proc.ProcessName)) app = proc.ProcessName + ".exe";
        } catch { }
    }

    public static string Snapshot(uint selfPid, int osBuild) {
        var sb = new StringBuilder(4096);
        sb.Append("{\"build\":").Append(osBuild).Append(",\"displays\":[");
        bool firstMon = true;
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr hm, IntPtr hdc, ref RECT r, IntPtr d) => {
            var mi = new MONITORINFOEX();
            mi.cbSize = Marshal.SizeOf(typeof(MONITORINFOEX));
            if (!GetMonitorInfo(hm, ref mi)) return true;
            if (!firstMon) sb.Append(',');
            firstMon = false;
            int w = Math.Max(0, mi.rcMonitor.right - mi.rcMonitor.left);
            int h = Math.Max(0, mi.rcMonitor.bottom - mi.rcMonitor.top);
            bool primary = (mi.dwFlags & 1u) != 0;
            sb.Append("{\"hmonitor\":").Append(hm.ToInt64())
              .Append(",\"id\":").Append(JsonStr(mi.szDevice))
              .Append(",\"x\":").Append(mi.rcMonitor.left)
              .Append(",\"y\":").Append(mi.rcMonitor.top)
              .Append(",\"w\":").Append(w)
              .Append(",\"h\":").Append(h)
              .Append(",\"primary\":").Append(primary ? "true" : "false")
              .Append('}');
            return true;
        }, IntPtr.Zero);

        sb.Append("],\"windows\":[");
        bool firstWin = true;
        EnumWindows((IntPtr hw, IntPtr l) => {
            if (!IsWindowVisible(hw)) return true;
            int ex = GetWindowLong(hw, -20);
            if ((ex & 0x00000080) != 0 && (ex & 0x00040000) == 0) return true;
            int len = GetWindowTextLength(hw);
            if (len <= 0) return true;
            uint pid = 0;
            GetWindowThreadProcessId(hw, out pid);
            if (pid == 0 || pid == selfPid) return true;

            int cloakedVal = 0;
            bool cloaked = DwmGetWindowAttribute(hw, 14, out cloakedVal, 4) == 0 && cloakedVal != 0;
            bool min = IsIconic(hw);
            if (cloaked && !min) return true;

            var titleSb = new StringBuilder(len + 1);
            GetWindowText(hw, titleSb, titleSb.Capacity);
            string title = titleSb.ToString().Trim();
            if (title.Length == 0) return true;

            RECT rect;
            if (DwmGetWindowAttribute(hw, 9, out rect, Marshal.SizeOf(typeof(RECT))) != 0) {
                GetWindowRect(hw, out rect);
            }
            int rw = Math.Max(0, rect.right - rect.left);
            int rh = Math.Max(0, rect.bottom - rect.top);
            if (!min && (rw == 0 || rh == 0)) return true;

            string app; bool admin;
            AppInfo(pid, out app, out admin);

            string disp = "";
            IntPtr hm = MonitorFromWindow(hw, 2u);
            if (hm != IntPtr.Zero) {
                var mi = new MONITORINFOEX();
                mi.cbSize = Marshal.SizeOf(typeof(MONITORINFOEX));
                if (GetMonitorInfo(hm, ref mi)) disp = mi.szDevice;
            }

            if (!firstWin) sb.Append(',');
            firstWin = false;
            sb.Append("{\"hwnd\":").Append(hw.ToInt64())
              .Append(",\"pid\":").Append(pid)
              .Append(",\"app\":").Append(JsonStr(app))
              .Append(",\"title\":").Append(JsonStr(title))
              .Append(",\"minimised\":").Append(min ? "true" : "false")
              .Append(",\"cloaked\":").Append(cloaked ? "true" : "false")
              .Append(",\"admin\":").Append(admin ? "true" : "false")
              .Append(",\"x\":").Append(rect.left)
              .Append(",\"y\":").Append(rect.top)
              .Append(",\"w\":").Append(rw)
              .Append(",\"h\":").Append(rh)
              .Append(",\"display\":").Append(JsonStr(disp))
              .Append('}');
            return true;
        }, IntPtr.Zero);
        sb.Append("]}");
        return sb.ToString();
    }
}
'@
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[LumapScreenList]::StartStdinReader()
$parent = Get-Process -Id __PID__ -ErrorAction SilentlyContinue
$osBuild = [Environment]::OSVersion.Version.Build
while ($parent -and !$parent.HasExited -and ![LumapScreenList]::Ended) {
    [Console]::Out.WriteLine([LumapScreenList]::Snapshot(__PID__, $osBuild))
    [Console]::Out.Flush()
    [void][LumapScreenList]::Wake.WaitOne(1000)
}
"#;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct StreamSlot {
    latest: Mutex<Option<Arc<Frame>>>,
    seen: AtomicU64,
    error: Mutex<Option<String>>,
}

impl StreamSlot {
    fn publish(&self, frame: Arc<Frame>) -> Option<Arc<Frame>> {
        let old = lock(&self.latest).replace(frame);
        self.seen.fetch_add(1, Ordering::AcqRel);
        old
    }

    fn fail(&self, reason: String) {
        lock(&self.error).get_or_insert(reason);
    }
}

struct HelperProcess {
    child: Child,
    stdin: Option<ChildStdin>,
    stop: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
}

impl HelperProcess {
    fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
    }
}

impl Drop for HelperProcess {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Windows live screen backend backed by `ffmpeg` `gfxcapture` and a `PowerShell` lister.
pub struct WinScreenBackend {
    tools: Option<Tools>,
    catalog: Arc<Mutex<ScreenCatalog>>,
    helper: Mutex<Option<HelperProcess>>,
    gfxcapture_cache: Mutex<Option<(PathBuf, bool)>>,
}

impl Default for WinScreenBackend {
    fn default() -> Self {
        Self {
            tools: None,
            catalog: Arc::new(Mutex::new(ScreenCatalog::default())),
            helper: Mutex::new(None),
            gfxcapture_cache: Mutex::new(None),
        }
    }
}

impl WinScreenBackend {
    /// Creates a Windows screen backend using explicit `tools` (for testing).
    #[must_use]
    pub fn with_tools(tools: Tools) -> Self {
        Self {
            tools: Some(tools),
            ..Self::default()
        }
    }

    fn tools(&self) -> Tools {
        self.tools.clone().unwrap_or_else(|| Tools::discover().0)
    }

    fn start_helper(&self) {
        let mut guard = lock(&self.helper);
        if let Some(h) = guard.as_mut() {
            if matches!(h.child.try_wait(), Ok(None)) {
                return;
            }
            h.stop();
            *guard = None;
        }
        let script = POWERSHELL_LIST_SCRIPT.replace("__PID__", &std::process::id().to_string());
        let Ok(mut child) = super::super::background("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            lock(&self.catalog).error = Some(ERR_POWERSHELL_BLOCKED.to_string());
            return;
        };
        let stdin = child.stdin.take();
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            lock(&self.catalog).error = Some(ERR_POWERSHELL_BLOCKED.to_string());
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let catalog = Arc::clone(&self.catalog);
        let reader = std::thread::Builder::new()
            .name("lumap-screen-list".into())
            .spawn(move || read_catalog_loop(stdout, &catalog, &stop_flag))
            .ok();
        *guard = Some(HelperProcess {
            child,
            stdin,
            stop,
            reader,
        });
    }

    fn verify_target(&self, req: &CaptureRequest) -> Result<(), SourceError> {
        let cat = lock(&self.catalog).clone();
        if let Some(err) = cat.error.as_ref() {
            return Err(SourceError::Video(PathBuf::from("screen"), err.clone()));
        }
        match &req.target {
            ScreenTarget::Window { hwnd, pid } => {
                if let Some(w) = cat.window(*hwnd) {
                    if w.pid != *pid {
                        return Err(SourceError::Video(
                            PathBuf::from("screen"),
                            ERR_PID_MISMATCH.to_string(),
                        ));
                    }
                } else if !cat.windows.is_empty() {
                    return Err(SourceError::Video(
                        PathBuf::from("screen"),
                        "Closed".to_string(),
                    ));
                }
            }
            ScreenTarget::Display { hmonitor, id } => {
                if !cat.displays.is_empty() && cat.display_for(*hmonitor, id).is_none() {
                    return Err(SourceError::Video(
                        PathBuf::from("screen"),
                        "Closed".to_string(),
                    ));
                }
                if !cat.exclude_from_capture_supported() && cat.windows_build.is_some() {
                    return Err(SourceError::Video(
                        PathBuf::from("screen"),
                        ERR_WIN10_2004.to_string(),
                    ));
                }
            }
        }
        Ok(())
    }
}

fn read_catalog_loop(stdout: ChildStdout, catalog: &Mutex<ScreenCatalog>, stop: &AtomicBool) {
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut saw_any = false;
    while !stop.load(Ordering::Relaxed) {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if let Ok(parsed) = parse_catalog_json(&line) {
                    saw_any = true;
                    *lock(catalog) = parsed;
                }
            }
        }
    }
    if !stop.load(Ordering::Relaxed) && !saw_any {
        lock(catalog).error = Some(ERR_POWERSHELL_BLOCKED.to_string());
    }
}

impl ScreenBackend for WinScreenBackend {
    fn supported(&self) -> bool {
        true
    }

    fn set_listing_active(&self, active: bool) {
        if active {
            self.start_helper();
        } else if let Some(mut h) = lock(&self.helper).take() {
            h.stop();
        }
    }

    fn catalog(&self) -> ScreenCatalog {
        lock(&self.catalog).clone()
    }

    fn check_capture_support(&self) -> Result<(), String> {
        let tools = self.tools();
        {
            let cache = lock(&self.gfxcapture_cache);
            if let Some((path, ok)) = cache.as_ref() {
                if path == &tools.ffmpeg {
                    return if *ok {
                        Ok(())
                    } else {
                        Err(ERR_NO_GFXCAPTURE.to_string())
                    };
                }
            }
        }
        let ok = super::super::run_with_timeout(
            super::super::background(&tools.ffmpeg)
                .args(["-hide_banner", "-filters"])
                .stdin(Stdio::null()),
            Duration::from_secs(10),
        )
        .is_ok_and(|out| {
            out.status.success() && filters_have_gfxcapture(&String::from_utf8_lossy(&out.stdout))
        });
        *lock(&self.gfxcapture_cache) = Some((tools.ffmpeg, ok));
        if ok {
            Ok(())
        } else {
            Err(ERR_NO_GFXCAPTURE.to_string())
        }
    }

    fn open(&self, req: &CaptureRequest) -> Result<Arc<dyn ScreenStream>, SourceError> {
        self.check_capture_support()
            .map_err(|e| SourceError::Video(PathBuf::from("screen"), e))?;
        self.verify_target(req)?;
        let tools = self.tools();
        let stream = WinScreenStream::start(&tools, req)
            .map_err(|why| SourceError::Video(PathBuf::from("screen"), why))?;
        Ok(Arc::new(stream))
    }

    fn thumbnail(&self, req: &CaptureRequest) -> Result<Option<Arc<Frame>>, String> {
        self.check_capture_support()?;
        let tools = self.tools();
        let stream = WinScreenStream::start(&tools, req)?;
        let deadline = std::time::Instant::now() + THUMB_TIMEOUT;
        while std::time::Instant::now() < deadline {
            if let Some(frame) = stream.latest() {
                stream.stop("done");
                return Ok(Some(frame));
            }
            if let Some(err) = stream.error() {
                return Err(err);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        stream.stop("timeout");
        Ok(None)
    }

    fn restore_window(&self, hwnd: u64) -> Result<(), String> {
        let mut guard = lock(&self.helper);
        if let Some(helper) = guard.as_mut() {
            if let Some(stdin) = helper.stdin.as_mut() {
                let cmd = format!("R {hwnd}\n");
                stdin
                    .write_all(cmd.as_bytes())
                    .and_then(|()| stdin.flush())
                    .map_err(|e| format!("could not restore window: {e}"))?;
                return Ok(());
            }
        }
        drop(guard);
        let script = format!(
            "Add-Type -Name W -Namespace L -MemberDefinition \
             '[DllImport(\"user32.dll\")] public static extern bool ShowWindow(IntPtr h, int c); \
              [DllImport(\"user32.dll\")] public static extern bool SetForegroundWindow(IntPtr h);'; \
             [void][L.W]::ShowWindow([IntPtr]{hwnd}, 9); \
             [void][L.W]::SetForegroundWindow([IntPtr]{hwnd})"
        );
        let _ = super::super::background("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        Ok(())
    }
}

struct WinScreenStream {
    size: (u32, u32),
    slot: Arc<StreamSlot>,
    child: Mutex<Child>,
}

impl WinScreenStream {
    fn start(tools: &Tools, req: &CaptureRequest) -> Result<Self, String> {
        let mut child = super::super::background(&tools.ffmpeg)
            .args(gfxcapture_args(req))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run {}: {e}", tools.ffmpeg.display()))?;
        let log = Arc::new(Mutex::new(VecDeque::new()));
        let (size_tx, size_rx) = channel();
        let drain = spawn_stderr_drain(child.stderr.take(), Arc::clone(&log), size_tx);
        let stdout = child.stdout.take();
        let answer = size_rx.recv_timeout(START_TIMEOUT);
        if let (Ok(size), Some(stdout)) = (answer, stdout) {
            if size.0 == 0
                || size.1 == 0
                || u64::from(size.0).saturating_mul(u64::from(size.1)) > MAX_DIM_PIXELS
                || (size.0 as usize)
                    .checked_mul(size.1 as usize)
                    .and_then(|px| px.checked_mul(4))
                    .is_none()
            {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(d) = drain {
                    let _ = d.join();
                }
                return Err(format!(
                    "invalid screen capture dimensions {}x{}",
                    size.0, size.1
                ));
            }
            let slot = Arc::new(StreamSlot::default());
            let reader_slot = Arc::clone(&slot);
            if let Err(e) = std::thread::Builder::new()
                .name("lumap-screen-cap".into())
                .spawn(move || read_frames(stdout, size, &reader_slot, &log, drain))
            {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("cannot start screen reader thread: {e}"));
            }
            Ok(Self {
                size,
                slot,
                child: Mutex::new(child),
            })
        } else {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(d) = drain {
                let _ = d.join();
            }
            Err(match answer {
                Err(RecvTimeoutError::Timeout) => "screen capture did not start".to_string(),
                _ => last_words(&log),
            })
        }
    }

    fn end(&self) {
        let mut child = lock(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl ScreenStream for WinScreenStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        lock(&self.slot.latest).clone()
    }

    fn frames_seen(&self) -> u64 {
        self.slot.seen.load(Ordering::Acquire)
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn error(&self) -> Option<String> {
        lock(&self.slot.error).clone()
    }

    fn stop(&self, why: &str) {
        self.slot.fail(why.to_string());
        self.end();
    }
}

impl Drop for WinScreenStream {
    fn drop(&mut self) {
        self.end();
    }
}

fn spawn_stderr_drain(
    stderr: Option<std::process::ChildStderr>,
    log: Arc<Mutex<VecDeque<String>>>,
    size_tx: std::sync::mpsc::Sender<(u32, u32)>,
) -> Option<JoinHandle<()>> {
    let stderr = stderr?;
    std::thread::Builder::new()
        .name("lumap-screen-log".into())
        .spawn(move || {
            let mut banner = Banner::default();
            let mut size_tx = Some(size_tx);
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
                let text = String::from_utf8_lossy(&buf).into_owned();
                buf.clear();
                for line in text
                    .split(['\r', '\n'])
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                {
                    let mut g = lock(&log);
                    if g.len() == LOG_LINES {
                        g.pop_front();
                    }
                    g.push_back(line.to_string());
                    drop(g);
                    if let Some(size) = banner.feed(line) {
                        if let Some(tx) = size_tx.take() {
                            let _ = tx.send(size);
                        }
                    }
                }
            }
        })
        .ok()
}

fn read_frames(
    mut out: ChildStdout,
    (width, height): (u32, u32),
    slot: &StreamSlot,
    log: &Mutex<VecDeque<String>>,
    drain: Option<JoinHandle<()>>,
) {
    let Some(bytes) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
    else {
        slot.fail(format!("frame size {width}x{height} overflows buffer"));
        return;
    };
    let mut spare: Option<Arc<Frame>> = None;
    loop {
        let mut rgba = spare
            .take()
            .and_then(|f| Arc::try_unwrap(f).ok())
            .map_or_else(|| vec![0; bytes], |f| f.rgba);
        if out.read_exact(&mut rgba).is_err() {
            break;
        }
        spare = slot.publish(Arc::new(Frame {
            width,
            height,
            rgba,
        }));
    }
    if let Some(d) = drain {
        let _ = d.join();
    }
    slot.fail(format!("Closed ({})", last_words(log)));
}

fn last_words(log: &Mutex<VecDeque<String>>) -> String {
    let g = lock(log);
    if g.is_empty() {
        return "ffmpeg ended".to_string();
    }
    let skip = g.len().saturating_sub(3);
    g.iter().skip(skip).cloned().collect::<Vec<_>>().join(" / ")
}

#[derive(Default)]
struct Banner {
    output: bool,
}

impl Banner {
    fn feed(&mut self, line: &str) -> Option<(u32, u32)> {
        let line = strip_context(line).trim();
        if line.starts_with("Output #") {
            self.output = true;
        } else if line.starts_with("Input #") {
            self.output = false;
        } else if self.output {
            return video_size(line);
        }
        None
    }
}

fn strip_context(line: &str) -> &str {
    let line = line.trim_end_matches(['\r', '\n']);
    if let Some(rest) = line.strip_prefix('[') {
        if let Some((ctx, after)) = rest.split_once("] ") {
            if ctx.contains(" @ ") {
                return after;
            }
        }
    }
    line
}

fn video_size(line: &str) -> Option<(u32, u32)> {
    let line = line.trim();
    if !line.starts_with("Stream #") {
        return None;
    }
    let (_, video) = line.split_once("Video:")?;
    video.split([' ', ',', '(', ')', '[', ']']).find_map(|tok| {
        let (w, h) = tok.split_once('x')?;
        let parse_dim = |s: &str| {
            (!s.is_empty() && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit()))
                .then(|| s.parse::<u32>().ok())
                .flatten()
        };
        Some((parse_dim(w)?, parse_dim(h)?))
    })
}
