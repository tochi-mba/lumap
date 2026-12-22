//! Synthetic OS pointer & keyboard injection plus workstation-lock / secure-desktop sensing.
//!
//! All `cfg(target_os = "windows")` code for pointer/keyboard injection lives exclusively inside
//! this module under `lumap-sources::live_input` so `xtask check-platforms-isolation` holds. Uses
//! zero `unsafe` Rust code by delegating `SendInput` and desktop-security P/Invoke calls to a
//! persistent hidden `PowerShell` helper process on Windows, which lives on a thread of its own
//! (`input_helper.rs`) so the frame loop never waits for it, and exposes [`FakeInputInjector`]
//! for deterministic unit testing across all platforms.

use std::collections::VecDeque;
use std::sync::Mutex;

#[path = "input_helper.rs"]
mod helper;
pub use helper::{Ender, HelperStarter, LineHelper, BUSY, SILENT, STOPPED};

/// Exact user-facing message shown when Windows UIPI blocks `SendInput` for an elevated window.
pub const BLOCKED_BY_WINDOWS_MSG: &str = "Windows does not allow it here";

/// Status of the active OS input desktop reported by the platform helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopSecurityState {
    /// Normal interactive desktop belonging to the signed-in user.
    UserDesktop,
    /// Workstation locked, UAC / administrator secure desktop, or screensaver desktop.
    LockedOrSecureDesktop,
    /// Helper unavailable or could not query desktop state.
    Unknown,
}

/// Mouse button targeted by synthetic pointer operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    /// Primary left mouse button.
    Left,
    /// Secondary right mouse button.
    Right,
}

/// Special virtual keys supported by synthetic keyboard injection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialKey {
    /// Enter / Return (`VK_RETURN`).
    Enter,
    /// Backspace (`VK_BACK`).
    Backspace,
    /// Tab (`VK_TAB`).
    Tab,
    /// Escape (`VK_ESCAPE`).
    Esc,
    /// Space (`VK_SPACE`).
    Space,
    /// Left arrow (`VK_LEFT`).
    Left,
    /// Right arrow (`VK_RIGHT`).
    Right,
    /// Up arrow (`VK_UP`).
    Up,
    /// Down arrow (`VK_DOWN`).
    Down,
    /// Home (`VK_HOME`).
    Home,
    /// End (`VK_END`).
    End,
    /// Delete (`VK_DELETE`).
    Delete,
}

impl SpecialKey {
    /// Windows virtual-key code (`VK_*`).
    #[must_use]
    pub const fn win_vk(self) -> u16 {
        match self {
            Self::Enter => 0x0D,
            Self::Backspace => 0x08,
            Self::Tab => 0x09,
            Self::Esc => 0x1B,
            Self::Space => 0x20,
            Self::Left => 0x25,
            Self::Up => 0x26,
            Self::Right => 0x27,
            Self::Down => 0x28,
            Self::Home => 0x24,
            Self::End => 0x23,
            Self::Delete => 0x2E,
        }
    }

    /// Parses a key name case-insensitively.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "enter" | "return" => Some(Self::Enter),
            "backspace" | "bksp" => Some(Self::Backspace),
            "tab" => Some(Self::Tab),
            "esc" | "escape" => Some(Self::Esc),
            "space" => Some(Self::Space),
            "left" | "arrowleft" => Some(Self::Left),
            "right" | "arrowright" => Some(Self::Right),
            "up" | "arrowup" => Some(Self::Up),
            "down" | "arrowdown" => Some(Self::Down),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            "delete" | "del" => Some(Self::Delete),
            _ => None,
        }
    }
}

/// Synthetic pointer action dispatched to [`InputInjector`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerInjectOp {
    /// Relative cursor motion in logical pixels.
    MoveDelta {
        /// Horizontal delta in pixels.
        dx: i32,
        /// Vertical delta in pixels.
        dy: i32,
    },
    /// Absolute desktop cursor coordinates in virtual screen pixels.
    MoveAbs {
        /// Target X coordinate.
        x: i32,
        /// Target Y coordinate.
        y: i32,
    },
    /// Press and hold a mouse button.
    ButtonDown(MouseButton),
    /// Release a held mouse button.
    ButtonUp(MouseButton),
    /// Press and immediately release a mouse button.
    Click(MouseButton),
    /// Two-finger wheel scroll (`dx` horizontal, `dy` vertical wheel steps).
    Scroll {
        /// Horizontal scroll steps.
        dx: i32,
        /// Vertical scroll steps.
        dy: i32,
    },
    /// Moves the pointer to the center of the specified monitor rectangle ("Bring it to the wall").
    BringToMonitor {
        /// Monitor left edge in virtual desktop pixels.
        x: i32,
        /// Monitor top edge in virtual desktop pixels.
        y: i32,
        /// Monitor width in pixels.
        width: u32,
        /// Monitor height in pixels.
        height: u32,
    },
}

/// Synthetic keyboard action dispatched to [`InputInjector`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyInjectOp {
    /// Types a sanitized UTF-8 string via Unicode keystrokes (`KEYEVENTF_UNICODE`).
    TypeText(String),
    /// Presses and releases a special navigation/control key.
    SpecialKey(SpecialKey),
}

/// Result of attempting a synthetic pointer or keyboard operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InjectOutcome {
    /// Input was delivered to the OS.
    Applied,
    /// Blocked by Windows UIPI (e.g. elevated / administrator window in foreground).
    BlockedByPrivilege(&'static str),
    /// Input blocked because the workstation is locked or on a secure UAC desktop.
    SecureDesktop,
    /// Input injection unavailable on this platform or helper exited.
    Unavailable(String),
}

impl InjectOutcome {
    /// Returns `Ok(())` when [`Self::Applied`], or a plain-English error string otherwise.
    pub fn into_result(self) -> Result<(), String> {
        match self {
            Self::Applied => Ok(()),
            Self::BlockedByPrivilege(msg) => Err(msg.to_string()),
            Self::SecureDesktop => Err("Computer is locked or on a secure prompt.".into()),
            Self::Unavailable(msg) => Err(msg),
        }
    }
}

/// Abstraction over OS synthetic input injection and desktop security probing.
pub trait InputInjector: Send + Sync {
    /// Injects a pointer movement, click, drag, scroll, or monitor-center move.
    fn inject_pointer(&self, op: PointerInjectOp) -> InjectOutcome;
    /// Injects UTF-8 text or a special virtual key.
    fn inject_key(&self, op: KeyInjectOp) -> InjectOutcome;
    /// Probes whether the interactive user desktop is active or locked/secure.
    fn desktop_state(&self) -> DesktopSecurityState;
    /// Reads current virtual desktop cursor coordinates, if available.
    fn cursor_position(&self) -> Option<(i32, i32)>;
}

/// Deterministic in-memory [`InputInjector`] for unit tests.
#[derive(Debug, Default)]
pub struct FakeInputInjector {
    inner: Mutex<FakeInputState>,
}

#[derive(Debug)]
struct FakeInputState {
    cursor: (i32, i32),
    blocked_by_admin: bool,
    desktop: DesktopSecurityState,
    pointer_ops: VecDeque<PointerInjectOp>,
    key_ops: VecDeque<KeyInjectOp>,
}

impl Default for FakeInputState {
    fn default() -> Self {
        Self {
            cursor: (640, 360),
            blocked_by_admin: false,
            desktop: DesktopSecurityState::UserDesktop,
            pointer_ops: VecDeque::new(),
            key_ops: VecDeque::new(),
        }
    }
}

impl FakeInputInjector {
    /// Creates a fake injector starting at `(640, 360)` on [`DesktopSecurityState::UserDesktop`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Simulates Windows blocking `SendInput` over an elevated administrator window.
    pub fn set_blocked_by_admin(&self, blocked: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.blocked_by_admin = blocked;
        }
    }

    /// Simulates workstation lock or UAC secure desktop.
    pub fn set_desktop_state(&self, state: DesktopSecurityState) {
        if let Ok(mut g) = self.inner.lock() {
            g.desktop = state;
        }
    }

    /// Sets the simulated cursor position.
    pub fn set_cursor(&self, x: i32, y: i32) {
        if let Ok(mut g) = self.inner.lock() {
            g.cursor = (x, y);
        }
    }

    /// Drains all recorded pointer operations in order.
    pub fn take_pointer_ops(&self) -> Vec<PointerInjectOp> {
        self.inner
            .lock()
            .map(|mut g| g.pointer_ops.drain(..).collect())
            .unwrap_or_default()
    }

    /// Drains all recorded keyboard operations in order.
    pub fn take_key_ops(&self) -> Vec<KeyInjectOp> {
        self.inner
            .lock()
            .map(|mut g| g.key_ops.drain(..).collect())
            .unwrap_or_default()
    }
}

impl InputInjector for FakeInputInjector {
    fn inject_pointer(&self, op: PointerInjectOp) -> InjectOutcome {
        let Ok(mut g) = self.inner.lock() else {
            return InjectOutcome::Unavailable("FakeInputInjector lock poisoned".into());
        };
        if g.desktop == DesktopSecurityState::LockedOrSecureDesktop {
            return InjectOutcome::SecureDesktop;
        }
        if g.blocked_by_admin {
            return InjectOutcome::BlockedByPrivilege(BLOCKED_BY_WINDOWS_MSG);
        }
        match op {
            PointerInjectOp::MoveDelta { dx, dy } => {
                g.cursor.0 = g.cursor.0.saturating_add(dx);
                g.cursor.1 = g.cursor.1.saturating_add(dy);
            }
            PointerInjectOp::MoveAbs { x, y } => {
                g.cursor = (x, y);
            }
            PointerInjectOp::BringToMonitor {
                x,
                y,
                width,
                height,
            } => {
                g.cursor = (
                    x.saturating_add((width / 2) as i32),
                    y.saturating_add((height / 2) as i32),
                );
            }
            PointerInjectOp::ButtonDown(_)
            | PointerInjectOp::ButtonUp(_)
            | PointerInjectOp::Click(_)
            | PointerInjectOp::Scroll { .. } => {}
        }
        g.pointer_ops.push_back(op);
        InjectOutcome::Applied
    }

    fn inject_key(&self, op: KeyInjectOp) -> InjectOutcome {
        let Ok(mut g) = self.inner.lock() else {
            return InjectOutcome::Unavailable("FakeInputInjector lock poisoned".into());
        };
        if g.desktop == DesktopSecurityState::LockedOrSecureDesktop {
            return InjectOutcome::SecureDesktop;
        }
        if g.blocked_by_admin {
            return InjectOutcome::BlockedByPrivilege(BLOCKED_BY_WINDOWS_MSG);
        }
        g.key_ops.push_back(op);
        InjectOutcome::Applied
    }

    fn desktop_state(&self) -> DesktopSecurityState {
        self.inner
            .lock()
            .map_or(DesktopSecurityState::Unknown, |g| g.desktop)
    }

    fn cursor_position(&self) -> Option<(i32, i32)> {
        self.inner.lock().ok().map(|g| g.cursor)
    }
}

/// Formats one wire line for the Windows input helper stdin protocol.
#[must_use]
pub fn format_pointer_line(op: PointerInjectOp) -> String {
    match op {
        PointerInjectOp::MoveDelta { dx, dy } => format!("M {dx} {dy}"),
        PointerInjectOp::MoveAbs { x, y } => format!("A {x} {y}"),
        PointerInjectOp::ButtonDown(MouseButton::Left) => "BD L".into(),
        PointerInjectOp::ButtonDown(MouseButton::Right) => "BD R".into(),
        PointerInjectOp::ButtonUp(MouseButton::Left) => "BU L".into(),
        PointerInjectOp::ButtonUp(MouseButton::Right) => "BU R".into(),
        PointerInjectOp::Click(MouseButton::Left) => "C L".into(),
        PointerInjectOp::Click(MouseButton::Right) => "C R".into(),
        PointerInjectOp::Scroll { dx, dy } => format!("W {dx} {dy}"),
        PointerInjectOp::BringToMonitor {
            x,
            y,
            width,
            height,
        } => {
            let cx = x.saturating_add((width / 2) as i32);
            let cy = y.saturating_add((height / 2) as i32);
            format!("A {cx} {cy}")
        }
    }
}

/// Formats one UTF-16 hex keyboard command (`KT <u16_hex,...>`) or VK command (`KV <vk>`).
#[must_use]
pub fn format_key_line(op: &KeyInjectOp) -> String {
    match op {
        KeyInjectOp::TypeText(text) => {
            let hex: Vec<String> = text.encode_utf16().map(|u| format!("{u:04x}")).collect();
            format!("KT {}", hex.join(","))
        }
        KeyInjectOp::SpecialKey(vk) => format!("KV {}", vk.win_vk()),
    }
}

/// Parses a single stdout response line from the Windows helper.
#[must_use]
pub fn parse_helper_reply(line: &str) -> InjectOutcome {
    let trimmed = line.trim();
    match trimmed {
        "OK" => InjectOutcome::Applied,
        "BLOCKED" => InjectOutcome::BlockedByPrivilege(BLOCKED_BY_WINDOWS_MSG),
        "SECURE" => InjectOutcome::SecureDesktop,
        other => InjectOutcome::Unavailable(format!("Input helper reply: {other}")),
    }
}

/// Parses a `POS <x> <y>` cursor reply line.
#[must_use]
pub fn parse_cursor_reply(line: &str) -> Option<(i32, i32)> {
    let rest = line.trim().strip_prefix("POS ")?;
    let (x_str, y_str) = rest.split_once(' ')?;
    Some((x_str.parse().ok()?, y_str.parse().ok()?))
}

/// Parses a `DESK <USER|SECURE|UNKNOWN>` reply line.
#[must_use]
pub fn parse_desktop_reply(line: &str) -> DesktopSecurityState {
    match line.trim() {
        "DESK USER" => DesktopSecurityState::UserDesktop,
        "DESK SECURE" => DesktopSecurityState::LockedOrSecureDesktop,
        _ => DesktopSecurityState::Unknown,
    }
}

/// A hidden `PowerShell` that runs `script` and answers one line with one line. It ends with
/// what is returned, and with lumap.
#[cfg(target_os = "windows")]
pub(super) fn line_helper(script: &str) -> Result<Box<dyn LineHelper>, String> {
    Ok(Box::new(win_helper::Worker::spawn_script(script)?))
}

#[cfg(target_os = "windows")]
mod win_helper {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, ChildStdin, ChildStdout, Stdio};
    use std::sync::{Arc, Mutex, PoisonError, TryLockError};

    const CS_TYPES: &str = r#"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class LumapInput {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx; public int dy; public uint mouseData; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit)] public struct INPUTUNION { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public INPUTUNION u; }
    [DllImport("user32.dll", SetLastError=true)] public static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT pt);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] public static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll")] public static extern bool CloseDesktop(IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool GetUserObjectInformationW(IntPtr h, int idx, byte[] buf, int len, out int need);
"#;

    const CS_METHODS: &str = r#"
    public static string DeskState() {
        IntPtr h = OpenInputDesktop(0, false, 0x0001);
        if (h == IntPtr.Zero) return "DESK SECURE";
        try {
            byte[] buf = new byte[256];
            int need = 0;
            if (!GetUserObjectInformationW(h, 2, buf, buf.Length, out need)) return "DESK SECURE";
            string name = Encoding.Unicode.GetString(buf, 0, Math.Max(0, need - 2)).TrimEnd('\0');
            return string.Equals(name, "Default", StringComparison.OrdinalIgnoreCase) ? "DESK USER" : "DESK SECURE";
        } finally { CloseDesktop(h); }
    }
    static uint SendMouse(int dx, int dy, uint data, uint flags) {
        var inp = new INPUT[1];
        inp[0].type = 0;
        inp[0].u.mi = new MOUSEINPUT { dx = dx, dy = dy, mouseData = data, dwFlags = flags, time = 0, dwExtraInfo = IntPtr.Zero };
        return SendInput(1, inp, Marshal.SizeOf(typeof(INPUT)));
    }
    static uint SendVk(ushort vk, bool up) {
        var inp = new INPUT[1];
        inp[0].type = 1;
        inp[0].u.ki = new KEYBDINPUT { wVk = vk, wScan = 0, dwFlags = up ? 0x0002u : 0u, time = 0, dwExtraInfo = IntPtr.Zero };
        return SendInput(1, inp, Marshal.SizeOf(typeof(INPUT)));
    }
    static uint SendUni(ushort ch, bool up) {
        var inp = new INPUT[1];
        inp[0].type = 1;
        inp[0].u.ki = new KEYBDINPUT { wVk = 0, wScan = ch, dwFlags = 0x0004u | (up ? 0x0002u : 0u), time = 0, dwExtraInfo = IntPtr.Zero };
        return SendInput(1, inp, Marshal.SizeOf(typeof(INPUT)));
    }
"#;

    /// `PX` reads the pointer in the pixels of the displays. Without the awareness Windows
    /// would give a scaled place on a scaled display, and lumap's own windows count in pixels.
    const CS_PIXEL: &str = r#"
    static string Pixel() {
        IntPtr old = IntPtr.Zero;
        try { old = SetThreadDpiAwarenessContext(new IntPtr(-4)); } catch (EntryPointNotFoundException) { }
        try { POINT pt; return GetCursorPos(out pt) ? ("POS " + pt.X + " " + pt.Y) : "NONE"; }
        finally { if (old != IntPtr.Zero) SetThreadDpiAwarenessContext(old); }
    }
"#;

    const CS_DISPATCH: &str = r#"
    public static string Handle(string line) {
        if (DeskState() != "DESK USER" && !line.StartsWith("Q") && !line.StartsWith("P")) return "SECURE";
        string[] p = line.Split(new[]{' '}, 3);
        if (p[0] == "Q") return DeskState();
        if (p[0] == "PX") return Pixel();
        if (p[0] == "P") { POINT pt; return GetCursorPos(out pt) ? ("POS " + pt.X + " " + pt.Y) : "POS 0 0"; }
        if (p[0] == "M") {
            int dx = int.Parse(p[1]), dy = int.Parse(p[2]);
            uint sent = SendMouse(dx, dy, 0, 0x0001);
            if (sent == 0) return "BLOCKED";
            return "OK";
        }
        if (p[0] == "A") return SetCursorPos(int.Parse(p[1]), int.Parse(p[2])) ? "OK" : "BLOCKED";
        if (p[0] == "BD") return SendMouse(0, 0, 0, p[1] == "R" ? 0x0008u : 0x0002u) > 0 ? "OK" : "BLOCKED";
        if (p[0] == "BU") return SendMouse(0, 0, 0, p[1] == "R" ? 0x0010u : 0x0004u) > 0 ? "OK" : "BLOCKED";
        if (p[0] == "C") {
            uint d = p[1] == "R" ? 0x0008u : 0x0002u, u = p[1] == "R" ? 0x0010u : 0x0004u;
            return (SendMouse(0, 0, 0, d) > 0 && SendMouse(0, 0, 0, u) > 0) ? "OK" : "BLOCKED";
        }
        if (p[0] == "W") {
            int dx = int.Parse(p[1]), dy = int.Parse(p[2]);
            if (dy != 0 && SendMouse(0, 0, unchecked((uint)(dy * 120)), 0x0800) == 0) return "BLOCKED";
            if (dx != 0 && SendMouse(0, 0, unchecked((uint)(dx * 120)), 0x1000) == 0) return "BLOCKED";
            return "OK";
        }
        if (p[0] == "KV") {
            ushort vk = ushort.Parse(p[1]);
            return (SendVk(vk, false) > 0 && SendVk(vk, true) > 0) ? "OK" : "BLOCKED";
        }
        if (p[0] == "KT" && p.Length > 1 && p[1].Length > 0) {
            foreach (string hx in p[1].Split(',')) {
                ushort u = Convert.ToUInt16(hx, 16);
                if (SendUni(u, false) == 0 || SendUni(u, true) == 0) return "BLOCKED";
            }
            return "OK";
        }
        return "OK";
    }
}
"#;

    pub(super) fn build_ps_script() -> String {
        format!(
            "$ErrorActionPreference = 'Stop';\nAdd-Type -TypeDefinition @'\n{CS_TYPES}{CS_METHODS}{CS_PIXEL}{CS_DISPATCH}\n'@;\nwhile ($null -ne ($l = [Console]::In.ReadLine())) {{ [Console]::Out.WriteLine([LumapInput]::Handle($l)); [Console]::Out.Flush(); }}"
        )
    }

    pub(super) struct Worker {
        /// Shared, so that a helper stuck on a line can be killed from another thread while
        /// `exchange` is blocked reading its answer (see `input_helper.rs`).
        pub(super) child: Arc<Mutex<Child>>,
        pub(super) stdin: ChildStdin,
        pub(super) stdout: BufReader<ChildStdout>,
    }

    impl Worker {
        /// Starts the helper. Called on the helper's own thread (see `input_helper.rs`).
        pub(super) fn spawn() -> Result<Self, String> {
            Self::spawn_script(&build_ps_script())
        }

        /// Starts a hidden `PowerShell` that runs `script`, which answers line by line.
        pub(super) fn spawn_script(script: &str) -> Result<Self, String> {
            let mut child = super::super::background("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Could not start a Windows helper: {e}"))?;
            let stdin = child.stdin.take().ok_or("No helper stdin")?;
            let stdout = BufReader::new(child.stdout.take().ok_or("No helper stdout")?);
            Ok(Self {
                child: Arc::new(Mutex::new(child)),
                stdin,
                stdout,
            })
        }
    }

    impl super::LineHelper for Worker {
        fn exchange(&mut self, line: &str) -> Result<String, String> {
            writeln!(self.stdin, "{line}").map_err(|e| e.to_string())?;
            self.stdin.flush().map_err(|e| e.to_string())?;
            let mut reply = String::new();
            let n = self
                .stdout
                .read_line(&mut reply)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("Input helper closed".into());
            }
            Ok(reply)
        }

        fn ender(&self) -> Option<super::helper::Ender> {
            let child = Arc::clone(&self.child);
            // Killing never waits: the stuck read then ends, and the helper's own thread drops
            // the worker, which waits for the process there. A lock held means that drop is
            // already ending it, so this never waits on the lock either.
            Some(Arc::new(move || match child.try_lock() {
                Ok(mut child) => {
                    let _ = child.kill();
                }
                Err(TryLockError::Poisoned(held)) => {
                    let _ = held.into_inner().kill();
                }
                Err(TryLockError::WouldBlock) => {}
            }))
        }
    }

    impl Drop for Worker {
        fn drop(&mut self) {
            let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Starts a helper of the same kind that runs `script` (the window hand's, `web_page/win.rs`).
#[cfg(target_os = "windows")]
pub(super) fn start_line_helper(script: &str) -> Result<Box<dyn LineHelper>, String> {
    win_helper::Worker::spawn_script(script).map(|w| Box::new(w) as Box<dyn LineHelper>)
}

/// Live OS [`InputInjector`] backed by Windows `SendInput` and desktop security APIs.
///
/// None of its calls waits for the helper: moves and keys are queued for the helper's own
/// thread, a move the helper could not make is reported by the next call, and the desktop's
/// state and the cursor are what the helper said last (asked afresh with each call).
pub struct OsInputInjector {
    /// The helper's thread; `None` where this platform has no helper.
    link: Option<helper::HelperLink>,
}

impl Default for OsInputInjector {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for OsInputInjector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OsInputInjector").finish_non_exhaustive()
    }
}

impl OsInputInjector {
    /// Creates an OS input injector (its helper and the helper's thread start the first time
    /// they are needed, on Windows).
    #[must_use]
    pub fn new() -> Self {
        #[cfg(target_os = "windows")]
        let link = Some(helper::HelperLink::new(std::sync::Arc::new(|| {
            win_helper::Worker::spawn().map(|w| Box::new(w) as Box<dyn LineHelper>)
        })));
        #[cfg(not(target_os = "windows"))]
        let link = None;
        Self { link }
    }

    /// An injector whose helper is started by `start` (on the helper's own thread), whatever
    /// the platform: tests give it a helper of their own.
    #[must_use]
    pub fn with_helper(start: HelperStarter) -> Self {
        Self {
            link: Some(helper::HelperLink::new(start)),
        }
    }

    /// How many moves and keys are still to be done, and how many are over since the start,
    /// whatever came of them. They are done on the helper's thread, which can be seconds after
    /// they were asked for: whoever wants to know whose a click is has to look here.
    #[must_use]
    pub fn injections(&self) -> (usize, u64) {
        self.link
            .as_ref()
            .map_or((0, 0), helper::HelperLink::injections)
    }

    /// Where the pointer is, in the pixels of the displays (as windows count them, however
    /// Windows scales the displays), and a moment no later than it was read there. It is what
    /// the helper said last, asked afresh with each call. It knows the pointer's place also
    /// where a window does not hear of it: while a file is dragged from another program.
    #[must_use]
    pub fn pointer_pixel(&self) -> Option<((i32, i32), std::time::Instant)> {
        self.link
            .as_ref()
            .and_then(helper::HelperLink::pointer_pixel)
    }
}

impl InputInjector for OsInputInjector {
    fn inject_pointer(&self, op: PointerInjectOp) -> InjectOutcome {
        match &self.link {
            Some(link) => link.inject(format_pointer_line(op)),
            None => InjectOutcome::Unavailable(
                "OS pointer injection is only supported on Windows.".into(),
            ),
        }
    }

    fn inject_key(&self, op: KeyInjectOp) -> InjectOutcome {
        match &self.link {
            Some(link) => link.inject(format_key_line(&op)),
            None => InjectOutcome::Unavailable(
                "OS keyboard injection is only supported on Windows.".into(),
            ),
        }
    }

    fn desktop_state(&self) -> DesktopSecurityState {
        self.link.as_ref().map_or(
            DesktopSecurityState::UserDesktop,
            helper::HelperLink::desktop_state,
        )
    }

    fn cursor_position(&self) -> Option<(i32, i32)> {
        self.link
            .as_ref()
            .and_then(helper::HelperLink::cursor_position)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn fake_injector_tracks_moves_clicks_keys_admin_block_and_secure_desktop() {
        let inj = FakeInputInjector::new();
        assert_eq!(inj.desktop_state(), DesktopSecurityState::UserDesktop);
        assert_eq!(inj.cursor_position(), Some((640, 360)));

        assert_eq!(
            inj.inject_pointer(PointerInjectOp::MoveDelta { dx: 15, dy: -10 }),
            InjectOutcome::Applied
        );
        assert_eq!(inj.cursor_position(), Some((655, 350)));

        assert_eq!(
            inj.inject_pointer(PointerInjectOp::BringToMonitor {
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
            }),
            InjectOutcome::Applied
        );
        assert_eq!(inj.cursor_position(), Some((2880, 540)));

        assert_eq!(
            inj.inject_key(KeyInjectOp::TypeText("hello".into())),
            InjectOutcome::Applied
        );
        assert_eq!(
            inj.inject_key(KeyInjectOp::SpecialKey(SpecialKey::Enter)),
            InjectOutcome::Applied
        );
        assert_eq!(inj.take_pointer_ops().len(), 2);
        assert_eq!(inj.take_key_ops().len(), 2);

        // Elevated foreground window blocks SendInput with exact user-facing wording.
        inj.set_blocked_by_admin(true);
        let err = inj
            .inject_pointer(PointerInjectOp::MoveDelta { dx: 10, dy: 0 })
            .into_result()
            .unwrap_err();
        assert_eq!(err, "Windows does not allow it here");
        assert_eq!(inj.cursor_position(), Some((2880, 540)));

        // Workstation lock / UAC secure desktop blocks injection and reports state.
        inj.set_blocked_by_admin(false);
        inj.set_desktop_state(DesktopSecurityState::LockedOrSecureDesktop);
        assert_eq!(
            inj.desktop_state(),
            DesktopSecurityState::LockedOrSecureDesktop
        );
        assert_eq!(
            inj.inject_key(KeyInjectOp::TypeText("secret".into())),
            InjectOutcome::SecureDesktop
        );
    }

    #[test]
    fn wire_formatters_and_reply_parsers_cover_all_ops() {
        assert_eq!(
            format_pointer_line(PointerInjectOp::MoveDelta { dx: -5, dy: 8 }),
            "M -5 8"
        );
        assert_eq!(
            format_pointer_line(PointerInjectOp::Scroll { dx: 0, dy: -2 }),
            "W 0 -2"
        );
        assert_eq!(
            format_pointer_line(PointerInjectOp::ButtonDown(MouseButton::Left)),
            "BD L"
        );
        assert_eq!(
            format_key_line(&KeyInjectOp::TypeText("Hi".into())),
            "KT 0048,0069"
        );
        assert_eq!(
            format_key_line(&KeyInjectOp::SpecialKey(SpecialKey::Enter)),
            "KV 13"
        );
        assert_eq!(parse_helper_reply("OK\n"), InjectOutcome::Applied);
        assert_eq!(
            parse_helper_reply("BLOCKED\r\n"),
            InjectOutcome::BlockedByPrivilege(BLOCKED_BY_WINDOWS_MSG)
        );
        assert_eq!(parse_helper_reply("SECURE"), InjectOutcome::SecureDesktop);
        assert_eq!(parse_cursor_reply("POS 123 -45\n"), Some((123, -45)));
        assert_eq!(
            parse_desktop_reply("DESK SECURE"),
            DesktopSecurityState::LockedOrSecureDesktop
        );
        assert_eq!(
            parse_desktop_reply("DESK USER"),
            DesktopSecurityState::UserDesktop
        );
    }
}
