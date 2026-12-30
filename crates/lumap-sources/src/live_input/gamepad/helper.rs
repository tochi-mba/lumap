//! The Windows helper: a `PowerShell` child that polls all four `XInput` slots, drives each
//! slot's motors, and holds up to [`MAX_SONY`] Sony HID handles (a `DualSense` or `DualShock` 4
//! on the cable or Bluetooth). Started once and kept while the hub lives.
//!
//! One pad never waits for another. Each Sony handle has a thread that reads it and a thread
//! that writes it (`ReadFile` and `WriteFile` on handles of their own, with no lock held), and a
//! report that waits is replaced by a newer one, so a Bluetooth pad that has gone away holds up
//! its own light bar and nothing else. Looking for pads that were plugged in has a thread too:
//! opening one asks it questions, and a dying pad answers slowly. A handle is closed by the
//! thread that uses it, because closing it from another would wait for the same slow pad; until
//! both have let go, the same pad is not opened again, so there are never more than two threads
//! to a pad.
//!
//! A pad's address is its serial number over Bluetooth. On the cable it has none, so it is asked
//! for the address it pairs with: the same pad has the same id either way, in any USB port.
//!
//! Protocol, stdin: `R <l> <r> <ms> <hz_x10> [<slot>]` (`XInput` rumble; no slot = the first
//! pad, `R 0 0 0 0` stops every slot), `H <hex> [<idx>]` (raw output report for Sony handle
//! `idx`, `0` when not said). The end of stdin ends the helper, after what waits is written.
//! Stdout, every 10 ms: one `X 1 <lx> <ly> <rx> <ry> <lt> <rt> <buttons> <hid> <slot>` line per
//! connected slot, or `X 0 0 0 0 0 0 0 0 <hid>` when none is, where `<hid>` is `0` or the first
//! open handle's `<pid>:<out_len>`; then one `S <idx> <pid>:<out_len> <serial|-> <hex|->` line
//! per open Sony handle with the latest input report it read.

use super::sony::{parse_sony_line, MAX_SONY};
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
using System.Collections.Generic;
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

    // Sony HID handles: one to write and one to read per pad, each used by a thread of its own.
    // _raw is the next report to write (a newer one takes its place), _held the paths some
    // thread still has open.
    const int MaxSony = __MAX_SONY__;
    static IntPtr[] _hw = Closed();
    static IntPtr[] _hr = Closed();
    static ushort[] _pid = new ushort[MaxSony];
    static int[] _outLen = new int[MaxSony];
    static long[] _gen = new long[MaxSony];
    static string[] _serial = new string[MaxSony];
    static byte[][] _in = new byte[MaxSony][];
    static byte[][] _raw = new byte[MaxSony][];
    static bool[] _writing = new bool[MaxSony];
    static AutoResetEvent[] _wake = new AutoResetEvent[MaxSony];
    static Dictionary<string, int> _held = new Dictionary<string, int>();
    public static volatile bool Ended;

    static IntPtr[] Closed() {
        var all = new IntPtr[MaxSony];
        for (int k = 0; k < MaxSony; k++) all[k] = None;
        return all;
    }

    static bool IsDualSense(ushort pid) { return pid == 0x0CE6 || pid == 0x0DF2; }

    static bool IsSonyPad(ushort pid) {
        return pid == 0x09CC || pid == 0x05C4 || pid == 0x0BA0 || IsDualSense(pid);
    }

    public static string HidTag() {
        lock (_lock) {
            for (int k = 0; k < MaxSony; k++) {
                if (_hw[k] != None) return _pid[k].ToString() + ":" + _outLen[k].ToString();
            }
        }
        return "0";
    }

    // One "S <idx> <pid>:<out_len> <serial|-> <hex|->" line per open handle.
    public static string SonyLines() {
        var all = new System.Text.StringBuilder();
        lock (_lock) {
            for (int i = 0; i < MaxSony; i++) {
                if (_hw[i] == None) continue;
                byte[] r = _in[i];
                all.Append("S ").Append(i).Append(' ').Append(_pid[i]).Append(':').Append(_outLen[i]).Append(' ');
                all.Append(string.IsNullOrEmpty(_serial[i]) ? "-" : _serial[i]).Append(' ');
                all.Append((r == null || r.Length == 0) ? "-" : BitConverter.ToString(r).Replace("-", "")).Append('\n');
            }
        }
        return all.ToString();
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
                    if (ok) {
                        lock (_lock) { if (_hw[hi] != None) { _raw[hi] = raw; _wake[hi].Set(); } }
                    }
                }
            }
            Ended = true;
        });
        t.IsBackground = true;
        t.Start();
    }

    static void SetMotor(uint slot, ushort l, ushort r) {
        var v = new Vibration { left = l, right = r };
        try { Set14(slot, ref v); } catch (DllNotFoundException) { Set91(slot, ref v); }
    }

    // Call with _lock held. Ends both threads of a handle; each closes its own.
    static void CloseSony(int i) {
        _gen[i]++;
        if (_hr[i] != None) { CancelIoEx(_hr[i], IntPtr.Zero); _hr[i] = None; }
        if (_hw[i] != None) { CancelIoEx(_hw[i], IntPtr.Zero); _hw[i] = None; }
        if (_wake[i] != null) { _wake[i].Set(); _wake[i] = null; }
        _pid[i] = 0; _outLen[i] = 0; _serial[i] = null; _in[i] = null; _raw[i] = null; _writing[i] = false;
    }

    static void LetGo(IntPtr h, string path) {
        CloseHandle(h);
        lock (_lock) {
            int n;
            if (_held.TryGetValue(path, out n) && n > 1) _held[path] = n - 1; else _held.Remove(path);
        }
    }

    static void StartWriter(int i, IntPtr h, int len, long gen, string path, AutoResetEvent wake) {
        var t = new Thread(() => {
            while (true) {
                byte[] raw;
                lock (_lock) {
                    if (_gen[i] != gen) break;
                    raw = _raw[i]; _raw[i] = null; _writing[i] = raw != null;
                }
                if (raw == null) { wake.WaitOne(1000); continue; }
                byte[] pkt = new byte[len];
                Array.Copy(raw, pkt, Math.Min(raw.Length, len));
                uint wr = 0;
                bool ok = WriteFile(h, pkt, (uint)len, out wr, IntPtr.Zero);
                lock (_lock) { if (!ok && _gen[i] == gen) CloseSony(i); }
            }
            LetGo(h, path);
        });
        t.IsBackground = true;
        t.Start();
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

    static void StartReader(int i, IntPtr h, int len, long gen, string path) {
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
                if (!mine) break;
            }
            lock (_lock) { if (_gen[i] == gen) CloseSony(i); }
            LetGo(h, path);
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

    // The address a pad on the cable pairs with, least significant byte first in the report.
    static string ReadAddress(IntPtr h, ushort pid, int featLen) {
        if (featLen < 7 || pid == 0x0BA0) return "";
        byte[] b = new byte[featLen];
        b[0] = IsDualSense(pid) ? (byte)0x09 : (byte)0x12;
        if (!HidD_GetFeature(h, b, b.Length)) return "";
        var s = new System.Text.StringBuilder();
        for (int i = 6; i >= 1; i--) s.Append(b[i].ToString("x2"));
        return s.ToString();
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
        if (serial.Length < 12) serial = ReadAddress(h, attr.Pid, caps.FeatLen);
        // Reading the calibration feature report turns on a Bluetooth pad's full input reports
        // (0x05 for a DualSense, and for a DualShock 4 over Bluetooth; 0x02 on its cable).
        if (caps.FeatLen > 0) {
            byte[] feat = new byte[caps.FeatLen];
            feat[0] = (IsDualSense(attr.Pid) || caps.OutLen >= 78) ? (byte)0x05 : (byte)0x02;
            HidD_GetFeature(h, feat, feat.Length);
        }
        IntPtr hr = (caps.InLen > 0) ? CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0u, IntPtr.Zero) : None;
        var wake = new AutoResetEvent(false);
        long gen;
        lock (_lock) {
            _hw[slot] = h; _hr[slot] = hr; _pid[slot] = attr.Pid; _outLen[slot] = caps.OutLen;
            _serial[slot] = serial; _in[slot] = null; _raw[slot] = null; _wake[slot] = wake;
            _gen[slot]++; gen = _gen[slot];
            _held[path] = hr == None ? 1 : 2;
        }
        StartWriter(slot, h, caps.OutLen, gen, path, wake);
        if (hr != None) StartReader(slot, hr, caps.InLen, gen, path);
    }

    // The first free Sony slot: -1 when some thread still has `path` open or all are taken.
    static int FreeSlot(string path) {
        lock (_lock) {
            if (_held.ContainsKey(path)) return -1;
            for (int k = 0; k < MaxSony; k++) { if (_hw[k] == None) return k; }
            return -1;
        }
    }

    public static void StartHidProbe() {
        var t = new Thread(() => {
            while (true) {
                try { EnsureHid(); } catch (Exception) { }
                Thread.Sleep(2000);
            }
        });
        t.IsBackground = true;
        t.Start();
    }

    static void EnsureHid() {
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

    // The end: motors off, and up to 0.3 s for what the Sony pads were last told.
    public static void ClearAll() {
        for (uint i = 0; i < 4; i++) { SetMotor(i, 0, 0); }
        for (int wait = 0; wait < 60; wait++) {
            bool waiting = false;
            lock (_lock) {
                for (int k = 0; k < MaxSony; k++) { if (_raw[k] != null || _writing[k]) waiting = true; }
            }
            if (!waiting) return;
            Thread.Sleep(5);
        }
    }

    public static bool Poll() {
        int active = -1;
        for (uint i = 0; i < 4; i++) {
            State si; uint r;
            try { r = Get14(i, out si); } catch (DllNotFoundException) { r = Get91(i, out si); }
            Live[i] = r == 0;
            Pads[i] = si;
            if (r == 0 && active < 0) active = (int)i;
        }
        long now = DateTime.UtcNow.Ticks;

        ushort[] wl = new ushort[4], wr = new ushort[4];
        ushort anyL, anyR;
        lock (_lock) {
            Level(4, now, out anyL, out anyR);
            for (int k = 0; k < 4; k++) { Level(k, now, out wl[k], out wr[k]); }
            if (active >= 0) {
                wl[active] = Math.Max(wl[active], anyL);
                wr[active] = Math.Max(wr[active], anyR);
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
[LumapPad]::StartHidProbe()
$parent = Get-Process -Id __PID__ -ErrorAction SilentlyContinue
try {
    while ($parent -and !$parent.HasExited -and ![LumapPad]::Ended) {
        $any = [LumapPad]::Poll()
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
        [Console]::Out.Write([LumapPad]::SonyLines())
        [Console]::Out.Flush()
        Start-Sleep -Milliseconds 10
    }
} finally {
    [LumapPad]::ClearAll()
}
"#
    .replace("__PID__", &pid.to_string())
    .replace("__MAX_SONY__", &MAX_SONY.to_string());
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
        let _ = child.wait();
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
