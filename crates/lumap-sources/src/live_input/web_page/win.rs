//! The Windows helper behind the window hand and the page opener: a hidden `PowerShell` that
//! answers one line at a time, like the input helper's, and ends with lumap.
//!
//! Every line that acts checks everything itself: the desktop is not locked, the window is
//! still there and still the same program's, not an administrator's, nobody's hands are on the
//! computer, the window is in front, and (for the mouse) the spot belongs to that window at
//! that moment. It runs aware of each display's own scaling, so all its numbers are real
//! pixels whatever a display is scaled to.

use crate::live_input::input_inject::{start_line_helper, LineHelper};

const TYPES: &str = r#"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class LumapHand {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct LASTINPUTINFO { public uint cbSize; public uint dwTime; }
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx; public int dy; public uint mouseData; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit)] public struct INPUTUNION { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public INPUTUNION u; }
    delegate bool EnumWindowsProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll", SetLastError=true)] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LASTINPUTINFO i);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint how);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint flags);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint how);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumWindowsProc p, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool GetUserObjectInformationW(IntPtr h, int idx, byte[] buf, int len, out int need);
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr p, uint access, out IntPtr t);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool GetTokenInformation(IntPtr t, int cls, out int v, int len, out int need);
"#;

const CHECKS: &str = r#"
    static uint ours = 0;
    static uint LastInput() {
        var i = new LASTINPUTINFO();
        i.cbSize = (uint)Marshal.SizeOf(typeof(LASTINPUTINFO));
        return GetLastInputInfo(ref i) ? i.dwTime : 0;
    }
    static void Mine() { Thread.Sleep(15); ours = LastInput(); }
    static bool Hands() {
        foreach (int vk in new[]{ 1, 2, 4, 0x10, 0x11, 0x12, 0x5B, 0x5C }) if ((GetAsyncKeyState(vk) & 0x8000) != 0) return true;
        uint last = LastInput();
        return last != ours && unchecked((uint)Environment.TickCount - last) < 700;
    }
    static bool Locked() {
        IntPtr h = OpenInputDesktop(0, false, 1);
        if (h == IntPtr.Zero) return true;
        try {
            byte[] buf = new byte[256];
            int need = 0;
            if (!GetUserObjectInformationW(h, 2, buf, buf.Length, out need)) return true;
            string name = Encoding.Unicode.GetString(buf, 0, Math.Max(0, need - 2)).TrimEnd('\0');
            return !string.Equals(name, "Default", StringComparison.OrdinalIgnoreCase);
        } finally { CloseDesktop(h); }
    }
    static bool Elevated(uint pid) {
        IntPtr p = OpenProcess(0x1000, false, pid);
        if (p == IntPtr.Zero) return true;
        try {
            IntPtr t;
            if (!OpenProcessToken(p, 8, out t)) return true;
            try { int v, n; return GetTokenInformation(t, 20, out v, 4, out n) && v != 0; }
            finally { CloseHandle(t); }
        } finally { CloseHandle(p); }
    }
    static bool Alive(IntPtr h, uint pid) {
        uint owner = 0;
        if (!IsWindow(h)) return false;
        GetWindowThreadProcessId(h, out owner);
        return owner == pid;
    }
    static bool InFront(IntPtr h) { return GetForegroundWindow() == h; }
    static bool Front(IntPtr h) {
        if (IsIconic(h)) { ShowWindow(h, 9); Thread.Sleep(350); }
        if (InFront(h)) return true;
        SetForegroundWindow(h);
        for (int i = 0; i < 8 && !InFront(h); i++) Thread.Sleep(15);
        if (InFront(h)) return true;
        uint other = 0, pid = 0, me = GetCurrentThreadId();
        IntPtr f = GetForegroundWindow();
        if (f != IntPtr.Zero) other = GetWindowThreadProcessId(f, out pid);
        bool joined = other != 0 && other != me && AttachThreadInput(me, other, true);
        try { BringWindowToTop(h); SetForegroundWindow(h); }
        finally { if (joined) AttachThreadInput(me, other, false); }
        for (int i = 0; i < 12 && !InFront(h); i++) Thread.Sleep(15);
        return InFront(h);
    }
    static string Trouble(IntPtr h, uint pid) {
        if (Locked()) return "LOCKED";
        if (!Alive(h, pid)) return "GONE";
        if (Elevated(pid) && !Elevated((uint)System.Diagnostics.Process.GetCurrentProcess().Id)) return "ADMIN";
        if (Hands()) return "HANDS";
        return null;
    }
"#;

const ACTS: &str = r#"
    static INPUT Mouse(uint flags, int data) {
        var i = new INPUT(); i.type = 0;
        i.u.mi = new MOUSEINPUT { dwFlags = flags, mouseData = unchecked((uint)data) };
        return i;
    }
    static INPUT Key(ushort vk, ushort ch, uint flags) {
        var i = new INPUT(); i.type = 1;
        i.u.ki = new KEYBDINPUT { wVk = vk, wScan = ch, dwFlags = flags };
        return i;
    }
    static bool Send(List<INPUT> all) {
        return SendInput((uint)all.Count, all.ToArray(), Marshal.SizeOf(typeof(INPUT))) == all.Count;
    }
    static string AtSpot(IntPtr h, string[] p, List<INPUT> all) {
        int w = int.Parse(p[3]), hh = int.Parse(p[4]);
        RECT c;
        if (IsIconic(h) || !GetClientRect(h, out c) || c.R != w || c.B != hh) return "OUTSIDE";
        var spot = new POINT { X = int.Parse(p[5]), Y = int.Parse(p[6]) };
        if (spot.X < 0 || spot.Y < 0 || spot.X >= w || spot.Y >= hh || !ClientToScreen(h, ref spot)) return "OUTSIDE";
        if (GetAncestor(WindowFromPoint(spot), 2) != h) return "COVERED";
        POINT was, now;
        bool known = GetCursorPos(out was);
        if (!SetCursorPos(spot.X, spot.Y)) return "LOCKED";
        try {
            if (!GetCursorPos(out now) || now.X != spot.X || now.Y != spot.Y) return "HANDS";
            if (GetAncestor(WindowFromPoint(spot), 2) != h) return "COVERED";
            bool sent = Send(all);
            Thread.Sleep(60);
            return sent ? "OK" : "LOCKED";
        } finally {
            // Put back, unless somebody has moved it since.
            if (known && GetCursorPos(out now) && now.X == spot.X && now.Y == spot.Y) SetCursorPos(was.X, was.Y);
            Mine();
        }
    }
    static string Tap(IntPtr h, string[] p) {
        bool right = p[7] == "R";
        var all = new List<INPUT>();
        for (int i = 0; i < int.Parse(p[8]); i++) { all.Add(Mouse(right ? 8u : 2u, 0)); all.Add(Mouse(right ? 0x10u : 4u, 0)); }
        return AtSpot(h, p, all);
    }
    static string Wheel(IntPtr h, string[] p) {
        int dx = int.Parse(p[7]), dy = int.Parse(p[8]);
        var all = new List<INPUT>();
        if (dy != 0) all.Add(Mouse(0x0800, dy * 120));
        if (dx != 0) all.Add(Mouse(0x1000, dx * 120));
        return all.Count == 0 ? "OK" : AtSpot(h, p, all);
    }
    static string Text(IntPtr h, string hex) {
        foreach (string u in hex.Split(',')) {
            if (u.Length == 0) continue;
            if (!InFront(h)) { Mine(); return "MOVED"; }
            ushort ch = Convert.ToUInt16(u, 16);
            if (!Send(new List<INPUT> { Key(0, ch, 4), Key(0, ch, 6) })) { Mine(); return "LOCKED"; }
        }
        Mine();
        return "OK";
    }
    static string Keys(IntPtr h, string list) {
        foreach (string chord in list.Split(',')) {
            if (chord.Length == 0) continue;
            if (!InFront(h)) { Mine(); return "MOVED"; }
            string[] keys = chord.Split('+');
            var all = new List<INPUT>();
            foreach (string k in keys) all.Add(Key(ushort.Parse(k), 0, Far(k)));
            for (int i = keys.Length - 1; i >= 0; i--) all.Add(Key(ushort.Parse(keys[i]), 0, 2 | Far(keys[i])));
            if (!Send(all)) { Mine(); return "LOCKED"; }
            Thread.Sleep(20);
        }
        Mine();
        return "OK";
    }
    static uint Far(string k) { int v = int.Parse(k); return v >= 0x21 && v <= 0x2E ? 1u : 0u; }
"#;

const WINDOWS: &str = r#"
    static string Place(IntPtr h, string[] p) {
        int x = int.Parse(p[3]), y = int.Parse(p[4]), w = int.Parse(p[5]), hh = int.Parse(p[6]);
        if (IsIconic(h) || IsZoomed(h)) ShowWindow(h, 9);
        // Twice: moving to a display with another scaling makes the window change its own size.
        for (int i = 0; i < 2; i++) { SetWindowPos(h, IntPtr.Zero, x, y, w, hh, 0x0014); Thread.Sleep(120); }
        RECT r;
        if (!GetWindowRect(h, out r)) return "GONE";
        int cx = (r.L + r.R) / 2, cy = (r.T + r.B) / 2;
        return cx >= x && cx < x + w && cy >= y && cy < y + hh ? "OK" : "BEHIND";
    }
    public static string Dir(string hex) {
        var sb = new StringBuilder();
        for (int i = 0; i + 4 <= hex.Length; i += 4) sb.Append((char)Convert.ToUInt16(hex.Substring(i, 4), 16));
        return sb.ToString();
    }
    public static string Wins(uint[] pids) {
        var mine = new HashSet<uint>(pids);
        var found = new List<string>();
        EnumWindows((h, l) => {
            uint pid = 0;
            GetWindowThreadProcessId(h, out pid);
            if (!mine.Contains(pid) || !IsWindowVisible(h) || GetWindow(h, 4) != IntPtr.Zero) return true;
            var cls = new StringBuilder(64);
            GetClassName(h, cls, 64);
            if (cls.ToString().StartsWith("Chrome_WidgetWin")) found.Add(h.ToInt64() + ":" + pid);
            return true;
        }, IntPtr.Zero);
        return "WINS " + string.Join(",", found.ToArray());
    }
    public static string Handle(string line) {
        SetThreadDpiAwarenessContext((IntPtr)(-4));
        string[] p = line.Split(' ');
        if (p[0] == "VOL") {
            if (Locked()) return "LOCKED";
            ushort v = ushort.Parse(p[1]);
            if (v < 0xAD || v > 0xAF) return "BAD";
            bool sent = Send(new List<INPUT> { Key(v, 0, 1), Key(v, 0, 3) });
            Mine();
            return sent ? "OK" : "LOCKED";
        }
        IntPtr h = (IntPtr)long.Parse(p[1]);
        uint pid = uint.Parse(p[2]);
        if (p[0] == "CLOSE" || p[0] == "PLACE") {
            if (!Alive(h, pid)) return "GONE";
            if (p[0] == "PLACE") return Place(h, p);
            return PostMessage(h, 0x0010, IntPtr.Zero, IntPtr.Zero) ? "OK" : "GONE";
        }
        string why = Trouble(h, pid);
        if (why != null) return why;
        bool front = Front(h);
        if (p[0] == "LOOK") {
            RECT c;
            if (IsIconic(h)) return "BEHIND";
            return GetClientRect(h, out c) && c.R > 0 && c.B > 0 ? "AT " + c.R + " " + c.B : "GONE";
        }
        // A press goes to whatever is under it, so it is judged by the spot; keys go to the
        // window in front, so they need this one to be it.
        if (p[0] == "TAP") return Tap(h, p);
        if (p[0] == "WHEEL") return Wheel(h, p);
        if (!front) return "BEHIND";
        if (p[0] == "TEXT") return Text(h, p[3]);
        if (p[0] == "KEYS") return Keys(h, p[3]);
        return "BAD";
    }
}
"#;

/// The lines are read by `PowerShell` itself, because only it can ask Windows which browser
/// runs with which profile folder.
const LOOP: &str = r#"
while ($null -ne ($l = [Console]::In.ReadLine())) {
    try {
        if ($l.StartsWith('WINS ')) {
            $dir = [LumapHand]::Dir($l.Substring(5))
            $own = @(Get-CimInstance Win32_Process -Filter "Name='msedge.exe' OR Name='chrome.exe'" |
                Where-Object { $_.CommandLine -and $_.CommandLine.Contains($dir) } |
                ForEach-Object { [uint32]$_.ProcessId })
            $out = [LumapHand]::Wins([uint32[]]$own)
        } else { $out = [LumapHand]::Handle($l) }
    } catch { $out = 'FAIL' }
    [Console]::Out.WriteLine($out); [Console]::Out.Flush()
}
"#;

fn script() -> String {
    format!(
        "$ErrorActionPreference = 'Stop';\nAdd-Type -TypeDefinition @'\n{TYPES}{CHECKS}{ACTS}{WINDOWS}\n'@;\n{LOOP}"
    )
}

/// Starts the helper, on whatever thread asks.
pub(super) fn start() -> Result<Box<dyn LineHelper>, String> {
    start_line_helper(&script())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Compiles the real helper, which nothing else in the tests does. Only on CI: it starts
    /// `PowerShell`, and a person's own computer is left alone. No line of it can reach a
    /// window: number 0 is none.
    #[test]
    fn the_helpers_program_compiles_and_answers() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        let mut helper = start().unwrap();
        assert_eq!(helper.exchange("CLOSE 0 0").unwrap().trim(), "GONE");
        assert_eq!(helper.exchange("nonsense").unwrap().trim(), "FAIL");
        let none = helper.exchange("WINS 006e006f006e0065003f").unwrap();
        assert_eq!(none.trim(), "WINS");
    }
}
