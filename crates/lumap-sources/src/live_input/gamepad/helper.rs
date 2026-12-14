//! The Windows helper: a `PowerShell` child that polls all four `XInput` slots, drives each
//! slot's motors, and holds up to four Sony HID handles (a `DualSense` or `DualShock` 4 on the
//! cable or Bluetooth), reading each one's input reports on a thread of its own (`ReadFile` on
//! a second handle, so writes never wait behind a read) and writing the output reports lumap
//! builds ([`super::sony`]). Started once and kept while the hub lives.
//!
//! Protocol, stdin: `R <l> <r> <ms> <hz_x10> [<slot>]` (`XInput` rumble; no slot = the first
//! pad, `R 0 0 0 0` stops every slot), `H <hex> [<idx>]` (raw output report for Sony handle
//! `idx`, `0` when not said). Stdout, every 10 ms: one
//! `X 1 <lx> <ly> <rx> <ry> <lt> <rt> <buttons> <hid> <slot>` line per connected slot, or
//! `X 0 0 0 0 0 0 0 0 <hid>` when none is, where `<hid>` is `0` or handle 0's
//! `<pid>:<out_len>`; then one `S <idx> <pid>:<out_len> <serial|-> <hex|->` line per open
//! Sony handle with the latest input report it read.

use super::sony::parse_sony_line;
use super::{parse_xinput_slot_line, Shared};
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Instant;

#[allow(clippy::too_many_lines)]
pub(super) fn spawn_xinput(
    shared: &Arc<Mutex<Shared>>,
    stop: &Arc<AtomicBool>,
) -> (Option<Child>, Option<ChildStdin>, Option<JoinHandle<()>>) {
    let pid = std::process::id();
    let script = r#"
$ErrorActionPreference = 'Stop';
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
public static class LumapPad {
    [StructLayout(LayoutKind.Sequential)]
    public struct State { public uint packet; public ushort buttons; public byte lt; public byte rt; public short lx; public short ly; public short rx; public short ry; }
    [StructLayout(LayoutKind.Sequential)]
    public struct Vibration { public ushort left; public ushort right; }
    [StructLayout(LayoutKind.Sequential)]
    public struct SpDevIf { public int cbSize; public Guid ClassGuid; public int Flags; public IntPtr Reserved; }
    [StructLayout(LayoutKind.Sequential)]
    public struct HidAttr { public int Size; public ushort Vid; public ushort Pid; public ushort Ver; }
    [StructLayout(LayoutKind.Sequential)]
    public struct HidCaps {
        public ushort Usage; public ushort UsagePage; public ushort InLen; public ushort OutLen; public ushort FeatLen;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 17)] public ushort[] Reserved;
        public ushort NumLink; public ushort NumInB; public ushort NumInV; public ushort NumInI;
        public ushort NumOutB; public ushort NumOutV; public ushort NumOutI;
        public ushort NumFeatB; public ushort NumFeatV; public ushort NumFeatI;
    }

    [DllImport("xinput1_4.dll", EntryPoint="XInputGetState")] static extern uint Get14(uint i, out State s);
    [DllImport("xinput9_1_0.dll", EntryPoint="XInputGetState")] static extern uint Get91(uint i, out State s);
    [DllImport("xinput1_4.dll", EntryPoint="XInputSetState")] static extern uint Set14(uint i, ref Vibration v);
    [DllImport("xinput9_1_0.dll", EntryPoint="XInputSetState")] static extern uint Set91(uint i, ref Vibration v);

    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("hid.dll")] static extern bool HidD_GetAttributes(IntPtr h, ref HidAttr a);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(IntPtr h, out IntPtr p);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr p);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr p, out HidCaps c);
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)] static extern bool HidD_GetSerialNumberString(IntPtr h, byte[] b, int len);
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)] static extern bool HidD_GetFeature(IntPtr h, byte[] b, int len);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern IntPtr SetupDiGetClassDevs(ref Guid g, IntPtr e, IntPtr hw, uint f);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern bool SetupDiEnumDeviceInterfaces(IntPtr d, IntPtr i, ref Guid g, uint idx, ref SpDevIf ifd);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr d, ref SpDevIf ifd, IntPtr b, uint sz, out uint req, IntPtr di);
    [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(IntPtr d);
    [DllImport("kernel32.dll", CharSet=CharSet.Auto, SetLastError=true)] static extern IntPtr CreateFile(string fn, uint acc, uint shr, IntPtr sec, uint disp, uint flg, IntPtr t);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool WriteFile(IntPtr h, byte[] b, uint len, out uint wr, IntPtr ov);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool ReadFile(IntPtr h, byte[] b, uint len, out uint rd, IntPtr ov);
    [DllImport("kernel32.dll")] static extern bool CancelIoEx(IntPtr h, IntPtr ov);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

    static readonly IntPtr None = (IntPtr)(-1);
    static readonly object _lock = new object();
    // Rumble targets: index 0..3 is an XInput slot, 4 is "the first pad".
    static ushort[] _tL = new ushort[5], _tR = new ushort[5];
    static long[] _t0 = new long[5], _t1 = new long[5];
    static uint[] _hz = new uint[5];
    static ushort[] _sentL = new ushort[4], _sentR = new ushort[4];
    public static State[] Pads = new State[4];
    public static bool[] Live = new bool[4];

    // Sony HID handles: one to write, one to read on its own thread, per pad.
    const int MaxSony = 4;
    static IntPtr[] _hw = new IntPtr[] { None, None, None, None };
    static IntPtr[] _hr = new IntPtr[] { None, None, None, None };
    static ushort[] _pid = new ushort[MaxSony];
    static int[] _outLen = new int[MaxSony];
    static long[] _gen = new long[MaxSony];
    static string[] _path = new string[MaxSony];
    static string[] _serial = new string[MaxSony];
    static byte[][] _in = new byte[MaxSony][];
    static byte[][] _raw = new byte[MaxSony][];
    static long _nextHidProbeTicks;

    static bool IsSonyPad(ushort pid) {
        return pid == 0x09CC || pid == 0x05C4 || pid == 0x0BA0 || pid == 0x0CE6 || pid == 0x0DF2;
    }

    public static string HidTag() {
        lock (_lock) { return _hw[0] == None ? "0" : (_pid[0].ToString() + ":" + _outLen[0].ToString()); }
    }

    // One "S <idx> <pid>:<out_len> <serial|-> <hex|->" line, or null when the handle is closed.
    public static string SonyLine(int i) {
        lock (_lock) {
            if (_hw[i] == None) return null;
            string ser = string.IsNullOrEmpty(_serial[i]) ? "-" : _serial[i];
            byte[] r = _in[i];
            string hex = (r == null || r.Length == 0) ? "-" : BitConverter.ToString(r).Replace("-", "");
            return "S " + i.ToString() + " " + _pid[i].ToString() + ":" + _outLen[i].ToString() + " " + ser + " " + hex;
        }
    }

    public static void StartStdinReader() {
        var t = new Thread(() => {
            string line;
            while ((line = Console.In.ReadLine()) != null) {
                var p = line.Split(' ');
                if (p.Length >= 4 && p[0] == "R") {
                    ushort l, r; uint ms; uint hz = 0; uint hzIn; int slot = 4; int sl;
                    if (ushort.TryParse(p[1], out l) && ushort.TryParse(p[2], out r) && uint.TryParse(p[3], out ms)) {
                        if (p.Length >= 5 && uint.TryParse(p[4], out hzIn)) hz = hzIn;
                        if (p.Length >= 6 && int.TryParse(p[5], out sl) && sl >= 0 && sl < 4) slot = sl;
                        lock (_lock) {
                            long now0 = DateTime.UtcNow.Ticks;
                            if (ms == 0 && slot == 4) {
                                for (int k = 0; k < 5; k++) _t1[k] = 0;
                            } else {
                                _tL[slot] = l; _tR[slot] = r; _hz[slot] = hz; _t0[slot] = now0;
                                _t1[slot] = ms == 0 ? 0 : now0 + (long)Math.Min(ms, 4000u) * 10000L;
                            }
                        }
                    }
                } else if (p.Length >= 2 && p[0] == "H" && p[1].Length % 2 == 0) {
                    string hex = p[1];
                    byte[] raw = new byte[hex.Length / 2];
                    bool ok = true;
                    for (int i = 0; i < raw.Length; i++) {
                        if (!byte.TryParse(hex.Substring(i * 2, 2), System.Globalization.NumberStyles.HexNumber, null, out raw[i])) { ok = false; break; }
                    }
                    int hi = 0; int hk;
                    if (p.Length >= 3 && int.TryParse(p[2], out hk) && hk >= 0 && hk < MaxSony) hi = hk;
                    if (ok) { lock (_lock) { _raw[hi] = raw; } }
                }
            }
        });
        t.IsBackground = true;
        t.Start();
    }

    static void SetMotor(uint slot, ushort l, ushort r) {
        var v = new Vibration { left = l, right = r };
        try { Set14(slot, ref v); } catch (DllNotFoundException) { Set91(slot, ref v); }
    }

    // Call with _lock held.
    static void CloseSony(int i) {
        _gen[i]++;
        if (_hr[i] != None) { CancelIoEx(_hr[i], IntPtr.Zero); CloseHandle(_hr[i]); _hr[i] = None; }
        if (_hw[i] != None) { CloseHandle(_hw[i]); _hw[i] = None; }
        _pid[i] = 0; _outLen[i] = 0; _path[i] = null; _serial[i] = null; _in[i] = null; _raw[i] = null;
    }

    // Call with _lock held.
    static void WriteRaw(int i, byte[] raw) {
        if (_hw[i] == None || _outLen[i] < 1 || raw == null) return;
        byte[] pkt = new byte[_outLen[i]];
        Array.Copy(raw, pkt, Math.Min(raw.Length, pkt.Length));
        uint wr = 0;
        if (!WriteFile(_hw[i], pkt, (uint)pkt.Length, out wr, IntPtr.Zero)) { CloseSony(i); }
    }

    static void Level(int k, long now, out ushort l, out ushort r) {
        l = 0; r = 0;
        if (now >= _t1[k]) return;
        bool on = true;
        if (_hz[k] > 0) {
            double elapsedMs = (now - _t0[k]) / 10000.0;
            double periodMs = 10000.0 / _hz[k];
            on = (elapsedMs % periodMs) < (periodMs * 0.55);
        }
        if (on) { l = _tL[k]; r = _tR[k]; }
    }

    static void StartReader(int i, IntPtr h, int len, long gen) {
        var t = new Thread(() => {
            byte[] buf = new byte[len];
            while (true) {
                uint got = 0;
                if (!ReadFile(h, buf, (uint)len, out got, IntPtr.Zero) || got == 0) break;
                byte[] copy = new byte[got];
                Array.Copy(buf, copy, (int)got);
                bool mine;
                lock (_lock) {
                    mine = _gen[i] == gen;
                    if (mine) _in[i] = copy;
                }
                if (!mine) return;
            }
            lock (_lock) { if (_gen[i] == gen) CloseSony(i); }
        });
        t.IsBackground = true;
        t.Start();
    }

    static string ReadSerial(IntPtr h) {
        byte[] b = new byte[256];
        if (!HidD_GetSerialNumberString(h, b, b.Length)) return "";
        string s = System.Text.Encoding.Unicode.GetString(b);
        int z = s.IndexOf('\0');
        if (z >= 0) s = s.Substring(0, z);
        var clean = new System.Text.StringBuilder();
        foreach (char c in s) { if (Uri.IsHexDigit(c) || c == ':' || c == '-') clean.Append(c); }
        return clean.ToString();
    }

    static void TryOpen(int slot, string path) {
        IntPtr h = CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0u, IntPtr.Zero);
        if (h == None) return;
        HidAttr attr = new HidAttr(); attr.Size = Marshal.SizeOf(attr);
        if (!HidD_GetAttributes(h, ref attr) || attr.Vid != 0x054C || !IsSonyPad(attr.Pid)) { CloseHandle(h); return; }
        IntPtr pp = IntPtr.Zero; HidCaps caps = new HidCaps();
        if (HidD_GetPreparsedData(h, out pp)) { HidP_GetCaps(pp, out caps); HidD_FreePreparsedData(pp); }
        if (caps.OutLen < 32) { CloseHandle(h); return; }
        string serial = ReadSerial(h);
        // Reading the calibration feature report turns on a Bluetooth pad's full input reports
        // (0x05 for a DualSense, and for a DualShock 4 over Bluetooth; 0x02 on its cable).
        if (caps.FeatLen > 0) {
            byte[] feat = new byte[caps.FeatLen];
            bool ds = attr.Pid == 0x0CE6 || attr.Pid == 0x0DF2;
            feat[0] = (ds || caps.OutLen >= 78) ? (byte)0x05 : (byte)0x02;
            HidD_GetFeature(h, feat, feat.Length);
        }
        IntPtr hr = (caps.InLen > 0) ? CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0u, IntPtr.Zero) : None;
        long gen;
        lock (_lock) {
            _hw[slot] = h; _hr[slot] = hr; _pid[slot] = attr.Pid; _outLen[slot] = caps.OutLen;
            _path[slot] = path; _serial[slot] = serial; _in[slot] = null; _raw[slot] = null;
            _gen[slot]++; gen = _gen[slot];
        }
        if (hr != None) StartReader(slot, hr, caps.InLen, gen);
    }

    // The first free Sony slot not already holding `path`: -1 when `path` is open or all are taken.
    static int FreeSlot(string path) {
        lock (_lock) {
            int free = -1;
            for (int k = 0; k < MaxSony; k++) {
                if (_hw[k] != None && _path[k] == path) return -1;
                if (_hw[k] == None && free < 0) free = k;
            }
            return free;
        }
    }

    static void EnsureHid(long nowTicks) {
        if (nowTicks < _nextHidProbeTicks) return;
        _nextHidProbeTicks = nowTicks + 20000000L;
        Guid g; HidD_GetHidGuid(out g);
        IntPtr devs = SetupDiGetClassDevs(ref g, IntPtr.Zero, IntPtr.Zero, 0x12);
        if (devs == None) return;
        try {
            SpDevIf ifd = new SpDevIf(); ifd.cbSize = (IntPtr.Size == 8) ? 32 : 28;
            for (uint idx = 0; SetupDiEnumDeviceInterfaces(devs, IntPtr.Zero, ref g, idx, ref ifd); idx++) {
                uint req = 0;
                SetupDiGetDeviceInterfaceDetail(devs, ref ifd, IntPtr.Zero, 0, out req, IntPtr.Zero);
                if (req == 0) continue;
                IntPtr mem = Marshal.AllocHGlobal((int)req);
                try {
                    Marshal.WriteInt32(mem, (IntPtr.Size == 8) ? 8 : 6);
                    if (!SetupDiGetDeviceInterfaceDetail(devs, ref ifd, mem, req, out req, IntPtr.Zero)) continue;
                    string path = Marshal.PtrToStringAuto(IntPtr.Add(mem, 4));
                    int slot = FreeSlot(path);
                    if (slot >= 0) TryOpen(slot, path);
                } finally { Marshal.FreeHGlobal(mem); }
            }
        } finally { SetupDiDestroyDeviceInfoList(devs); }
    }

    public static void ClearAll() {
        for (uint i = 0; i < 4; i++) { SetMotor(i, 0, 0); }
        lock (_lock) {
            for (int k = 0; k < MaxSony; k++) {
                if (_raw[k] != null) WriteRaw(k, _raw[k]);
                CloseSony(k);
            }
        }
    }

    public static bool Poll(out State s, out bool hidReady) {
        int active = -1;
        s = new State();
        for (uint i = 0; i < 4; i++) {
            State si; uint r;
            try { r = Get14(i, out si); } catch (DllNotFoundException) { r = Get91(i, out si); }
            Live[i] = r == 0;
            Pads[i] = si;
            if (r == 0 && active < 0) { active = (int)i; s = si; }
        }
        long now = DateTime.UtcNow.Ticks;
        EnsureHid(now);

        ushort[] wl = new ushort[4], wr = new ushort[4];
        ushort anyL, anyR;
        lock (_lock) {
            Level(4, now, out anyL, out anyR);
            for (int k = 0; k < 4; k++) { Level(k, now, out wl[k], out wr[k]); }
            if (active >= 0) {
                wl[active] = Math.Max(wl[active], anyL);
                wr[active] = Math.Max(wr[active], anyR);
            }
            hidReady = false;
            for (int k = 0; k < MaxSony; k++) {
                if (_hw[k] == None) continue;
                hidReady = true;
                if (_raw[k] != null) { byte[] raw = _raw[k]; _raw[k] = null; WriteRaw(k, raw); }
            }
        }
        for (int k = 0; k < 4; k++) {
            if (Live[k]) {
                if (wl[k] != _sentL[k] || wr[k] != _sentR[k]) {
                    SetMotor((uint)k, wl[k], wr[k]);
                    _sentL[k] = wl[k]; _sentR[k] = wr[k];
                }
            } else {
                _sentL[k] = 0; _sentR[k] = 0;
            }
        }
        return active >= 0;
    }
}
'@
[LumapPad]::StartStdinReader()
$parent = Get-Process -Id __PID__ -ErrorAction SilentlyContinue
try {
    while ($parent -and !$parent.HasExited) {
        $st = New-Object LumapPad+State
        $hidOk = $false
        $any = [LumapPad]::Poll([ref]$st, [ref]$hidOk)
        $hf = [LumapPad]::HidTag()
        if ($any) {
            for ($i = 0; $i -lt 4; $i++) {
                if ([LumapPad]::Live[$i]) {
                    $p = [LumapPad]::Pads[$i]
                    [Console]::Out.WriteLine("X 1 $($p.lx) $($p.ly) $($p.rx) $($p.ry) $($p.lt) $($p.rt) $($p.buttons) $hf $i")
                }
            }
        } else {
            [Console]::Out.WriteLine("X 0 0 0 0 0 0 0 0 $hf")
        }
        for ($k = 0; $k -lt 4; $k++) {
            $sl = [LumapPad]::SonyLine($k)
            if ($sl) { [Console]::Out.WriteLine($sl) }
        }
        [Console]::Out.Flush()
        Start-Sleep -Milliseconds 10
    }
} finally {
    [LumapPad]::ClearAll()
}
"#
    .replace("__PID__", &pid.to_string());
    let Ok(mut child) = super::super::background("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return (None, None, None);
    };
    let stdin = child.stdin.take();
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        return (None, None, None);
    };
    let s = Arc::clone(shared);
    let st = Arc::clone(stop);
    let handle = std::thread::Builder::new()
        .name("lumap-xinput-gamepad".into())
        .spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if st.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line else { break };
                if let Some(reading) = parse_xinput_slot_line(&line) {
                    let mut g = s.lock().unwrap_or_else(PoisonError::into_inner);
                    g.take_xinput(reading, Instant::now());
                } else if let Some(sony) = parse_sony_line(&line) {
                    let mut g = s.lock().unwrap_or_else(PoisonError::into_inner);
                    g.take_sony(&sony, Instant::now());
                }
            }
        })
        .ok();
    (Some(child), stdin, handle)
}
