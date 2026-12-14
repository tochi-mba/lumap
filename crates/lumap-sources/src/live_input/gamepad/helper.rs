//! The Windows helper: a `PowerShell` child that polls all four `XInput` slots, drives each
//! slot's motors, and holds the one Sony HID handle (`DualShock` 4 lightbar, or raw
//! `DualSense` reports lumap builds). Started once and kept while the hub lives.
//!
//! Protocol, stdin: `R <l> <r> <ms> <hz_x10> [<slot>]` (rumble; no slot = the first pad or
//! the HID motors, `R 0 0 0 0` stops every slot), `L <r> <g> <b> <on> <off>` (`DualShock` 4
//! lightbar), `H <hex>` (raw HID output report). Stdout, every 10 ms: one
//! `X 1 <lx> <ly> <rx> <ry> <lt> <rt> <buttons> <hid> <slot>` line per connected slot, or
//! `X 0 0 0 0 0 0 0 0 <hid>` when none is, where `<hid>` is `0` or `<pid>:<out_len>`.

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
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern IntPtr SetupDiGetClassDevs(ref Guid g, IntPtr e, IntPtr hw, uint f);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern bool SetupDiEnumDeviceInterfaces(IntPtr d, IntPtr i, ref Guid g, uint idx, ref SpDevIf ifd);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr d, ref SpDevIf ifd, IntPtr b, uint sz, out uint req, IntPtr di);
    [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(IntPtr d);
    [DllImport("kernel32.dll", CharSet=CharSet.Auto, SetLastError=true)] static extern IntPtr CreateFile(string fn, uint acc, uint shr, IntPtr sec, uint disp, uint flg, IntPtr t);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool WriteFile(IntPtr h, byte[] b, uint len, out uint wr, IntPtr ov);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

    static readonly object _lock = new object();
    // Rumble targets: index 0..3 is an XInput slot, 4 is "the first pad" (or the HID motors).
    static ushort[] _tL = new ushort[5], _tR = new ushort[5];
    static long[] _t0 = new long[5], _t1 = new long[5];
    static uint[] _hz = new uint[5];
    static ushort[] _sentL = new ushort[4], _sentR = new ushort[4];
    public static State[] Pads = new State[4];
    public static bool[] Live = new bool[4];
    static byte[] _raw;
    static bool _rawDirty;
    static ushort _hidPid;

    static byte _curR = 232, _curG = 111, _curB = 44, _curOn = 0, _curOff = 0;
    static bool _hidDirty;
    static IntPtr _hid = (IntPtr)(-1);
    static int _hidOutLen;
    static long _nextHidProbeTicks;
    static byte _lastHidL, _lastHidR;

    static bool IsDualSense() { return _hidPid == 0x0CE6 || _hidPid == 0x0DF2; }

    public static string HidTag() { return _hid == (IntPtr)(-1) ? "0" : (_hidPid.ToString() + ":" + _hidOutLen.ToString()); }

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
                    if (ok) { lock (_lock) { _raw = raw; _rawDirty = true; } }
                } else if (p.Length >= 6 && p[0] == "L") {
                    byte cr, cg, cb, con, coff;
                    if (byte.TryParse(p[1], out cr) && byte.TryParse(p[2], out cg) && byte.TryParse(p[3], out cb)
                        && byte.TryParse(p[4], out con) && byte.TryParse(p[5], out coff)) {
                        lock (_lock) {
                            _curR = cr; _curG = cg; _curB = cb; _curOn = con; _curOff = coff;
                            _hidDirty = true;
                        }
                    }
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

    static uint Crc32Bt(byte[] pkt, int lenWithoutCrc) {
        uint crc = 0xFFFFFFFFu ^ 0xA2u;
        for (int k = 0; k < 8; k++) crc = ((crc & 1u) != 0) ? ((crc >> 1) ^ 0xEDB88320u) : (crc >> 1);
        for (int i = 0; i < lenWithoutCrc; i++) {
            crc ^= pkt[i];
            for (int k = 0; k < 8; k++) crc = ((crc & 1u) != 0) ? ((crc >> 1) ^ 0xEDB88320u) : (crc >> 1);
        }
        return ~crc;
    }

    static void CloseHid() {
        if (_hid != (IntPtr)(-1)) { CloseHandle(_hid); _hid = (IntPtr)(-1); _hidOutLen = 0; _hidPid = 0; }
    }

    static void WriteRaw(byte[] raw) {
        if (_hid == (IntPtr)(-1) || _hidOutLen < 1 || raw == null) return;
        byte[] pkt = new byte[_hidOutLen];
        Array.Copy(raw, pkt, Math.Min(raw.Length, pkt.Length));
        uint wr = 0;
        if (!WriteFile(_hid, pkt, (uint)pkt.Length, out wr, IntPtr.Zero)) { CloseHid(); }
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

    static void EnsureHid(long nowTicks) {
        if (_hid != (IntPtr)(-1) || nowTicks < _nextHidProbeTicks) return;
        _nextHidProbeTicks = nowTicks + 20000000L;
        Guid g; HidD_GetHidGuid(out g);
        IntPtr devs = SetupDiGetClassDevs(ref g, IntPtr.Zero, IntPtr.Zero, 0x12);
        if (devs == (IntPtr)(-1)) return;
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
                    IntPtr h = CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0u, IntPtr.Zero);
                    if (h == (IntPtr)(-1)) continue;
                    HidAttr attr = new HidAttr(); attr.Size = Marshal.SizeOf(attr);
                    if (!HidD_GetAttributes(h, ref attr) || attr.Vid != 0x054C
                        || (attr.Pid != 0x09CC && attr.Pid != 0x05C4 && attr.Pid != 0x0BA0
                            && attr.Pid != 0x0CE6 && attr.Pid != 0x0DF2)) {
                        CloseHandle(h); continue;
                    }
                    IntPtr pp = IntPtr.Zero; HidCaps caps = new HidCaps();
                    if (HidD_GetPreparsedData(h, out pp)) { HidP_GetCaps(pp, out caps); HidD_FreePreparsedData(pp); }
                    if (caps.OutLen >= 32) {
                        _hid = h; _hidOutLen = caps.OutLen; _hidPid = attr.Pid; _hidDirty = true; return;
                    }
                    CloseHandle(h);
                } finally { Marshal.FreeHGlobal(mem); }
            }
        } finally { SetupDiDestroyDeviceInfoList(devs); }
    }

    static void WriteHid(byte lb, byte rb, byte r, byte g, byte b, byte on, byte off, bool xinputActive) {
        if (_hid == (IntPtr)(-1) || _hidOutLen < 32 || IsDualSense()) return;
        byte[] pkt = new byte[_hidOutLen];
        if (_hidOutLen >= 78) {
            pkt[0] = 0x11; pkt[1] = 0xC0; pkt[2] = 0x20;
            pkt[3] = xinputActive ? (byte)0x06 : (byte)0x07;
            pkt[6] = rb; pkt[7] = lb; pkt[8] = r; pkt[9] = g; pkt[10] = b; pkt[11] = on; pkt[12] = off;
            uint crc = Crc32Bt(pkt, 74);
            pkt[74] = (byte)(crc & 0xFF); pkt[75] = (byte)((crc >> 8) & 0xFF);
            pkt[76] = (byte)((crc >> 16) & 0xFF); pkt[77] = (byte)((crc >> 24) & 0xFF);
        } else {
            pkt[0] = 0x05;
            pkt[1] = xinputActive ? (byte)0x06 : (byte)0x07;
            pkt[4] = rb; pkt[5] = lb; pkt[6] = r; pkt[7] = g; pkt[8] = b; pkt[9] = on; pkt[10] = off;
        }
        uint wr = 0;
        if (!WriteFile(_hid, pkt, (uint)pkt.Length, out wr, IntPtr.Zero)) { CloseHid(); }
    }

    public static void ClearAll() {
        for (uint i = 0; i < 4; i++) { SetMotor(i, 0, 0); }
        lock (_lock) { WriteHid(0, 0, _curR, _curG, _curB, 0, 0, false); }
        CloseHid();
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
        hidReady = _hid != (IntPtr)(-1);

        ushort[] wl = new ushort[4], wr = new ushort[4];
        ushort anyL, anyR;
        byte lr, lg, lb, lon, loff;
        bool flushHid = false;
        byte[] raw = null;
        lock (_lock) {
            Level(4, now, out anyL, out anyR);
            for (int k = 0; k < 4; k++) { Level(k, now, out wl[k], out wr[k]); }
            if (active >= 0) {
                wl[active] = Math.Max(wl[active], anyL);
                wr[active] = Math.Max(wr[active], anyR);
            }
            lr = _curR; lg = _curG; lb = _curB; lon = _curOn; loff = _curOff;
            byte hl = (active < 0) ? (byte)(anyL >> 8) : (byte)0;
            byte hr = (active < 0) ? (byte)(anyR >> 8) : (byte)0;
            if (_hidDirty || hl != _lastHidL || hr != _lastHidR) {
                flushHid = hidReady;
                _hidDirty = false;
                _lastHidL = hl;
                _lastHidR = hr;
            }
            if (_rawDirty && hidReady) { raw = _raw; _rawDirty = false; }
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
        if (flushHid) {
            WriteHid(_lastHidL, _lastHidR, lr, lg, lb, lon, loff, active >= 0);
        }
        if (raw != null) { WriteRaw(raw); }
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
                }
            }
        })
        .ok();
    (Some(child), stdin, handle)
}
