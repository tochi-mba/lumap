//! Captures the computer's live audio output for beat and band analysis (`LiveEar`).
//!
//! On Windows, a dedicated worker thread (`lumap-system-sound`) runs a hidden PowerShell helper
//! using WASAPI loopback (`IAudioClient` + `IAudioCaptureClient`). Where Windows allows it,
//! process loopback excludes lumap's own process tree; otherwise it captures the default output
//! endpoint (which lumap's own beat bus ignores while lumap's own songs sound). When the default
//! output device changes, the helper reopens on the new endpoint. More than 0.25 s without
//! non-silent packets reports [`SoundState::Silent`]. Other platforms use `StubSystemSound`,
//! and [`FakeSystemSound`] drives deterministic tests.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Duration without non-silent audio packets before reporting [`SoundState::Silent`].
pub const SILENCE_TIMEOUT: Duration = Duration::from_millis(250);

/// Default sample rate assumed when no device has reported one yet.
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;

/// Live state of the computer's system sound stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundState {
    /// Non-silent audio packets are arriving.
    Playing,
    /// No non-silent audio packets have arrived for more than 0.25 s.
    Silent,
    /// No default audio output device is present.
    NoDevice,
    /// Capture was refused (for example exclusive mode or a protected stream).
    Refused,
}

/// Stream of mono `f32` PCM samples from the computer's sound output.
pub trait SystemSound: Send {
    /// Sample rate in Hz of samples returned by [`SystemSound::read`].
    fn sample_rate(&self) -> u32 {
        DEFAULT_SAMPLE_RATE
    }

    /// Clears `into`, fills it with any newly captured mono `f32` samples in `-1.0..=1.0`,
    /// and returns the current [`SoundState`].
    fn read(&mut self, into: &mut Vec<f32>) -> SoundState;
}

/// Tracks the 0.25 s silence timeout from packet arrivals and sample amplitudes.
#[derive(Debug, Clone, Copy)]
pub struct SilenceTracker {
    last_sound: Option<Instant>,
    state: SoundState,
}

impl Default for SilenceTracker {
    fn default() -> Self {
        Self {
            last_sound: None,
            state: SoundState::Silent,
        }
    }
}

impl SilenceTracker {
    /// Updates state from a status packet and its mono samples at `now`.
    pub fn observe(&mut self, raw_state: SoundState, samples: &[f32], now: Instant) -> SoundState {
        match raw_state {
            SoundState::NoDevice => {
                self.last_sound = None;
                self.state = SoundState::NoDevice;
            }
            SoundState::Refused => {
                self.last_sound = None;
                self.state = SoundState::Refused;
            }
            SoundState::Silent => {
                if self
                    .last_sound
                    .is_none_or(|t| now.saturating_duration_since(t) > SILENCE_TIMEOUT)
                {
                    self.state = SoundState::Silent;
                }
            }
            SoundState::Playing => {
                let has_signal = samples.iter().any(|s| s.is_finite() && s.abs() >= 1e-6);
                if has_signal {
                    self.last_sound = Some(now);
                    self.state = SoundState::Playing;
                } else if self
                    .last_sound
                    .is_none_or(|t| now.saturating_duration_since(t) > SILENCE_TIMEOUT)
                {
                    self.state = SoundState::Silent;
                }
            }
        }
        self.state
    }

    /// Evaluates current state at `now` when no packet arrived on this poll.
    #[must_use]
    pub fn poll(&mut self, now: Instant) -> SoundState {
        if self.state == SoundState::Playing
            && self
                .last_sound
                .is_none_or(|t| now.saturating_duration_since(t) > SILENCE_TIMEOUT)
        {
            self.state = SoundState::Silent;
        }
        self.state
    }
}

#[derive(Debug)]
struct FakeInner {
    sample_rate: u32,
    state: SoundState,
    chunks: VecDeque<(Vec<f32>, SoundState)>,
}

/// Controllable fake system sound stream for deterministic unit tests.
#[derive(Debug, Clone)]
pub struct FakeSystemSound(Arc<Mutex<FakeInner>>);

impl FakeSystemSound {
    /// Creates an empty fake stream at `sample_rate` Hz (starting [`SoundState::Silent`]).
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        Self(Arc::new(Mutex::new(FakeInner {
            sample_rate: sample_rate.max(8_000),
            state: SoundState::Silent,
            chunks: VecDeque::new(),
        })))
    }

    /// Enqueues a chunk of mono `f32` samples with its [`SoundState`].
    pub fn push(&self, samples: &[f32], state: SoundState) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        g.chunks.push_back((samples.to_vec(), state));
    }

    /// Sets the fallback state returned once queued chunks are drained.
    pub fn set_state(&self, state: SoundState) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        g.state = state;
    }

    /// Updates the reported sample rate in Hz.
    pub fn set_sample_rate(&self, rate: u32) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        g.sample_rate = rate.max(8_000);
    }

    /// Clears all queued chunks.
    pub fn clear(&self) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        g.chunks.clear();
    }
}

impl SystemSound for FakeSystemSound {
    fn sample_rate(&self) -> u32 {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sample_rate
    }

    fn read(&mut self, into: &mut Vec<f32>) -> SoundState {
        into.clear();
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((chunk, first_state)) = g.chunks.pop_front() else {
            return g.state;
        };
        into.extend_from_slice(&chunk);
        let mut state = first_state;
        while let Some((_, next_state)) = g.chunks.front() {
            if *next_state != first_state {
                break;
            }
            if let Some((more, st)) = g.chunks.pop_front() {
                into.extend_from_slice(&more);
                state = st;
            }
        }
        g.state = state;
        state
    }
}

/// Non-Windows stub returning [`SoundState::NoDevice`].
#[cfg(not(target_os = "windows"))]
#[derive(Debug, Default, Clone, Copy)]
pub struct StubSystemSound;

#[cfg(not(target_os = "windows"))]
impl SystemSound for StubSystemSound {
    fn read(&mut self, into: &mut Vec<f32>) -> SoundState {
        into.clear();
        SoundState::NoDevice
    }
}

/// Opens the platform's live system sound stream.
#[must_use]
pub fn open() -> Box<dyn SystemSound> {
    #[cfg(target_os = "windows")]
    {
        Box::new(WindowsSystemSound::start())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Box::new(StubSystemSound)
    }
}

/// Whether [`open_microphone`] can open one on this system yet.
#[must_use]
pub const fn microphone_works_here() -> bool {
    cfg!(target_os = "windows")
}

/// Opens this computer's microphone, as the same kind of stream. Only ever called for somebody
/// who has said yes to it ([`crate::room_note::listen`]).
#[must_use]
pub fn open_microphone() -> Box<dyn SystemSound> {
    #[cfg(target_os = "windows")]
    {
        Box::new(WindowsSystemSound::start_microphone())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Box::new(StubSystemSound)
    }
}

/// Binary packet magic (`LPCM`).
const PACKET_MAGIC: [u8; 4] = *b"LPCM";
/// Maximum samples accepted in a single framed packet (protects against corrupt streams).
const MAX_PACKET_SAMPLES: usize = 65_536;

/// Decoded 16-byte packet header from the Windows WASAPI helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    /// Captured stream state.
    pub state: SoundState,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Number of mono `f32` samples following the header.
    pub count: usize,
}

/// Parses a 16-byte `LPCM` packet header.
#[must_use]
pub fn parse_packet_header(header: &[u8; 16]) -> Option<PacketHeader> {
    if header[0..4] != PACKET_MAGIC {
        return None;
    }
    let state = match header[4] {
        0 => SoundState::Playing,
        1 => SoundState::Silent,
        2 => SoundState::NoDevice,
        3 => SoundState::Refused,
        _ => return None,
    };
    let sample_rate = u32::from_le_bytes([header[8], header[9], header[10], header[11]]).max(8_000);
    let count = u32::from_le_bytes([header[12], header[13], header[14], header[15]]) as usize;
    if count > MAX_PACKET_SAMPLES {
        return None;
    }
    Some(PacketHeader {
        state,
        sample_rate,
        count,
    })
}

#[cfg(target_os = "windows")]
mod win {
    use super::{
        parse_packet_header, SilenceTracker, SoundState, SystemSound, DEFAULT_SAMPLE_RATE,
        PACKET_MAGIC,
    };
    use std::collections::VecDeque;
    use std::io::{BufReader, Read};
    use std::process::Stdio;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    const WINDOWS_WASAPI_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$code = @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;

[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator {
    int EnumAudioEndpoints(int dataFlow, int dwStateMask, out IntPtr ppDevices);
    int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice ppDevice);
}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice {
    int Activate(ref Guid id, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object ppInterface);
    int OpenPropertyStore(int stgmAccess, out IntPtr ppProperties);
    int GetId([MarshalAs(UnmanagedType.LPWStr)] out string ppstrId);
}
[Guid("1CB9AD4C-DBFA-4c32-B178-C2F568A703B2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioClient {
    int Initialize(int shareMode, uint streamFlags, long hnsBufferDuration, long hnsPeriodicity, IntPtr pFormat, IntPtr audioSessionGuid);
    int GetBufferSize(out uint pNumBufferFrames);
    int GetStreamLatency(out long phnsLatency);
    int GetCurrentPadding(out uint pNumPaddingFrames);
    int IsFormatSupported(int shareMode, IntPtr pFormat, out IntPtr ppClosestMatch);
    int GetMixFormat(out IntPtr ppDeviceFormat);
    int GetDevicePeriod(out long phnsDefaultDevicePeriod, out long phnsMinimumDevicePeriod);
    int Start();
    int Stop();
    int Reset();
    int SetEventHandle(IntPtr eventHandle);
    int GetService(ref Guid riid, [MarshalAs(UnmanagedType.IUnknown)] out object ppv);
}
[Guid("C8ADBD64-E71E-48a0-A4DE-185C395CD317"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioCaptureClient {
    int GetBuffer(out IntPtr ppData, out uint pNumFramesToRead, out uint pdwFlags, out ulong pu64DevicePosition, out ulong pu64QPCPosition);
    int ReleaseBuffer(uint numFramesRead);
    int GetNextPacketSize(out uint pNumFramesInNextPacket);
}
[Guid("41D949AB-9862-444A-80F6-C261334DA5EB"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IActivateAudioInterfaceCompletionHandler {
    void ActivateCompleted(IActivateAudioInterfaceAsyncOperation operation);
}
[Guid("72A22D78-CDE4-431D-B8CC-843A71199B6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IActivateAudioInterfaceAsyncOperation {
    int GetActivateResult(out int activateResult, [MarshalAs(UnmanagedType.IUnknown)] out object activatedInterface);
}
[Guid("94EA2B94-E9CC-49E0-C0FF-EE64CA8F5B90"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAgileObject {}
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}

[StructLayout(LayoutKind.Sequential)]
struct AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
    public uint TargetProcessId;
    public uint ProcessLoopbackMode;
}
[StructLayout(LayoutKind.Sequential)]
struct AUDIOCLIENT_ACTIVATION_PARAMS {
    public uint ActivationType;
    public AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS ProcessLoopbackParams;
}
[StructLayout(LayoutKind.Sequential)]
struct PROPVARIANT_BLOB {
    public ushort vt;
    public ushort r1, r2, r3;
    public uint cbSize;
    public IntPtr pBlobData;
}
[StructLayout(LayoutKind.Sequential)]
struct WAVEFORMATEX {
    public ushort wFormatTag;
    public ushort nChannels;
    public uint nSamplesPerSec;
    public uint nAvgBytesPerSec;
    public ushort nBlockAlign;
    public ushort wBitsPerSample;
    public ushort cbSize;
}

class Handler : IActivateAudioInterfaceCompletionHandler, IAgileObject {
    public ManualResetEvent Done = new ManualResetEvent(false);
    public int Hr = -1;
    public object Result;
    public void ActivateCompleted(IActivateAudioInterfaceAsyncOperation op) {
        try { op.GetActivateResult(out Hr, out Result); } catch {}
        Done.Set();
    }
}

public static class LumapSystemSound {
    [DllImport("mmdevapi.dll", CharSet = CharSet.Unicode)]
    static extern int ActivateAudioInterfaceAsync(string path, ref Guid riid, IntPtr pv, IActivateAudioInterfaceCompletionHandler handler, out IActivateAudioInterfaceAsyncOperation op);

    static readonly Guid IID_IAudioClient = new Guid("1CB9AD4C-DBFA-4c32-B178-C2F568A703B2");
    static readonly Guid IID_IAudioCaptureClient = new Guid("C8ADBD64-E71E-48a0-A4DE-185C395CD317");
    static readonly Guid SUBTYPE_FLOAT = new Guid("00000003-0000-0010-8000-00aa00389b71");

    static void WritePacket(Stream stdout, byte status, uint rate, float[] mono, int count) {
        byte[] buf = new byte[16 + count * 4];
        buf[0] = (byte)'L'; buf[1] = (byte)'P'; buf[2] = (byte)'C'; buf[3] = (byte)'M';
        buf[4] = status; buf[5] = 1;
        Buffer.BlockCopy(BitConverter.GetBytes(rate), 0, buf, 8, 4);
        Buffer.BlockCopy(BitConverter.GetBytes((uint)count), 0, buf, 12, 4);
        if (count > 0) Buffer.BlockCopy(mono, 0, buf, 16, count * 4);
        stdout.Write(buf, 0, buf.Length);
        stdout.Flush();
    }

    static bool TryProcessLoopback(uint pid, uint rate, out IAudioClient client, out int channels, out int bits, out bool isFloat) {
        client = null; channels = 2; bits = 32; isFloat = true;
        IAudioClient resClient = null;
        bool ok = false;
        var t = new Thread(() => {
            try {
                var ap = new AUDIOCLIENT_ACTIVATION_PARAMS {
                    ActivationType = 1,
                    ProcessLoopbackParams = new AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId = pid, ProcessLoopbackMode = 1 }
                };
                IntPtr pAp = Marshal.AllocHGlobal(Marshal.SizeOf(ap));
                Marshal.StructureToPtr(ap, pAp, false);
                var pv = new PROPVARIANT_BLOB { vt = 65, cbSize = (uint)Marshal.SizeOf(ap), pBlobData = pAp };
                IntPtr pPv = Marshal.AllocHGlobal(Marshal.SizeOf(pv));
                Marshal.StructureToPtr(pv, pPv, false);
                var iid = IID_IAudioClient;
                var h = new Handler();
                IActivateAudioInterfaceAsyncOperation op;
                int hr = ActivateAudioInterfaceAsync("VAD\\Process_Loopback", ref iid, pPv, h, out op);
                if (hr == 0 && h.Done.WaitOne(1500) && h.Hr == 0 && h.Result != null) {
                    var cl = (IAudioClient)h.Result;
                    var wf = new WAVEFORMATEX {
                        wFormatTag = 3,
                        nChannels = 2,
                        nSamplesPerSec = rate,
                        wBitsPerSample = 32,
                        nBlockAlign = 8,
                        nAvgBytesPerSec = rate * 8,
                        cbSize = 0
                    };
                    IntPtr pWf = Marshal.AllocHGlobal(Marshal.SizeOf(wf));
                    Marshal.StructureToPtr(wf, pWf, false);
                    int initHr = cl.Initialize(0, 0x00020000u, 2000000L, 0, pWf, IntPtr.Zero);
                    Marshal.FreeHGlobal(pWf);
                    if (initHr == 0) { resClient = cl; ok = true; }
                    else { try { Marshal.ReleaseComObject(cl); } catch {} }
                }
                Marshal.FreeHGlobal(pPv);
                Marshal.FreeHGlobal(pAp);
            } catch {}
        });
        t.SetApartmentState(ApartmentState.MTA);
        t.IsBackground = true;
        t.Start();
        t.Join(2000);
        client = resClient;
        return ok;
    }

    static bool IsRefused(int hr) {
        return hr == unchecked((int)0x80070005) || hr == unchecked((int)0x8889000A);
    }

    // flow 0: what the computer plays. flow 1: its microphone.
    public static void Run(uint pid, int flow) {
        Stream stdout = Console.OpenStandardOutput();
        var en = (IMMDeviceEnumerator)(new MMDeviceEnumerator());
        float[] mono = new float[8192];
        byte[] raw = new byte[65536];
        while (true) {
            try { System.Diagnostics.Process.GetProcessById((int)pid); } catch { break; }
            IMMDevice dev = null;
            string devId = null;
            IAudioClient client = null;
            IAudioCaptureClient cap = null;
            try {
                int hr = en.GetDefaultAudioEndpoint(flow, 1, out dev);
                if (hr != 0 || dev == null) {
                    WritePacket(stdout, 2, 48000, mono, 0);
                    Thread.Sleep(250);
                    continue;
                }
                dev.GetId(out devId);
                uint rate = 48000;
                int ch = 2;
                int bits = 32;
                bool isFloat = true;
                bool usedProc = flow == 0 && TryProcessLoopback(pid, rate, out client, out ch, out bits, out isFloat);
                if (!usedProc) {
                    var iidC = IID_IAudioClient;
                    object o;
                    hr = dev.Activate(ref iidC, 23, IntPtr.Zero, out o);
                    if (hr != 0) {
                        WritePacket(stdout, IsRefused(hr) ? (byte)3 : (byte)2, rate, mono, 0);
                        Thread.Sleep(250);
                        continue;
                    }
                    client = (IAudioClient)o;
                    IntPtr fmt = IntPtr.Zero;
                    hr = client.GetMixFormat(out fmt);
                    if (hr != 0 || fmt == IntPtr.Zero) {
                        WritePacket(stdout, 2, rate, mono, 0);
                        Thread.Sleep(250);
                        continue;
                    }
                    try {
                        ushort tag = (ushort)Marshal.ReadInt16(fmt, 0);
                        ch = (ushort)Marshal.ReadInt16(fmt, 2);
                        rate = (uint)Marshal.ReadInt32(fmt, 4);
                        bits = (ushort)Marshal.ReadInt16(fmt, 14);
                        if (tag == 3) isFloat = true;
                        else if (tag == 1) isFloat = false;
                        else if (tag == 0xFFFE) {
                            byte[] gb = new byte[16];
                            Marshal.Copy(IntPtr.Add(fmt, 24), gb, 0, 16);
                            isFloat = (new Guid(gb) == SUBTYPE_FLOAT);
                        } else isFloat = false;
                        hr = client.Initialize(0, flow == 0 ? 0x00020000u : 0u, 2000000L, 0, fmt, IntPtr.Zero);
                    } finally {
                        Marshal.FreeCoTaskMem(fmt);
                    }
                    if (hr != 0) {
                        WritePacket(stdout, IsRefused(hr) ? (byte)3 : (byte)2, rate, mono, 0);
                        Thread.Sleep(250);
                        continue;
                    }
                }
                var iidCap = IID_IAudioCaptureClient;
                object capObj;
                hr = client.GetService(ref iidCap, out capObj);
                if (hr != 0) {
                    WritePacket(stdout, IsRefused(hr) ? (byte)3 : (byte)2, rate, mono, 0);
                    Thread.Sleep(250);
                    continue;
                }
                cap = (IAudioCaptureClient)capObj;
                hr = client.Start();
                if (hr != 0) {
                    WritePacket(stdout, IsRefused(hr) ? (byte)3 : (byte)2, rate, mono, 0);
                    Thread.Sleep(250);
                    continue;
                }
                int ticks = 0;
                while (true) {
                    if ((ticks % 50) == 0) {
                        try { System.Diagnostics.Process.GetProcessById((int)pid); } catch { return; }
                        IMMDevice curDev;
                        if (en.GetDefaultAudioEndpoint(flow, 1, out curDev) != 0 || curDev == null) break;
                        string curId; curDev.GetId(out curId);
                        try { Marshal.ReleaseComObject(curDev); } catch {}
                        if (curId != devId) break;
                    }
                    ticks++;
                    int totalMono = 0;
                    bool invalid = false;
                    while (true) {
                        uint pkt = 0;
                        int phr = cap.GetNextPacketSize(out pkt);
                        if (phr != 0) { invalid = true; break; }
                        if (pkt == 0) break;
                        IntPtr data; uint frames; uint flags; ulong dp; ulong qp;
                        int ghr = cap.GetBuffer(out data, out frames, out flags, out dp, out qp);
                        if (ghr != 0) { invalid = true; break; }
                        try {
                            int n = (int)frames;
                            if (totalMono + n > mono.Length) Array.Resize(ref mono, totalMono + n + 1024);
                            if ((flags & 2u) != 0 || data == IntPtr.Zero) {
                                Array.Clear(mono, totalMono, n);
                            } else {
                                int byteCount = n * ch * (bits / 8);
                                if (byteCount > raw.Length) Array.Resize(ref raw, byteCount);
                                Marshal.Copy(data, raw, 0, byteCount);
                                float invCh = 1.0f / Math.Max(1, ch);
                                int stride = ch * (bits / 8);
                                for (int f = 0; f < n; f++) {
                                    float sum = 0.0f;
                                    int fOff = f * stride;
                                    for (int c = 0; c < ch; c++) {
                                        int off = fOff + c * (bits / 8);
                                        if (isFloat && bits == 32) {
                                            sum += BitConverter.ToSingle(raw, off);
                                        } else if (!isFloat && bits == 16) {
                                            sum += BitConverter.ToInt16(raw, off) / 32768.0f;
                                        } else if (!isFloat && bits == 32) {
                                            sum += BitConverter.ToInt32(raw, off) / 2147483648.0f;
                                        }
                                    }
                                    mono[totalMono + f] = sum * invCh;
                                }
                            }
                            totalMono += n;
                        } finally {
                            cap.ReleaseBuffer(frames);
                        }
                    }
                    if (invalid) break;
                    if (totalMono > 0) {
                        WritePacket(stdout, 0, rate, mono, totalMono);
                    } else if ((ticks % 5) == 0) {
                        WritePacket(stdout, 1, rate, mono, 0);
                    }
                    Thread.Sleep(10);
                }
            } catch {
                Thread.Sleep(250);
            } finally {
                try { if (client != null) client.Stop(); } catch {}
                try { if (cap != null) Marshal.ReleaseComObject(cap); } catch {}
                try { if (client != null) Marshal.ReleaseComObject(client); } catch {}
                try { if (dev != null) Marshal.ReleaseComObject(dev); } catch {}
            }
        }
    }
}
'@
Add-Type -TypeDefinition $code
[LumapSystemSound]::Run([uint32]$env:LUMAP_PID, [int]$env:LUMAP_FLOW)
"#;

    struct Shared {
        sample_rate: u32,
        samples: VecDeque<f32>,
        tracker: SilenceTracker,
    }

    /// Windows WASAPI loopback audio reader running on its own worker thread.
    pub struct WindowsSystemSound {
        shared: Arc<Mutex<Shared>>,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl WindowsSystemSound {
        /// Spawns the background capture worker thread.
        #[must_use]
        pub fn start() -> Self {
            Self::start_on(false)
        }

        /// Spawns the worker on the computer's microphone instead of what it plays.
        #[must_use]
        pub fn start_microphone() -> Self {
            Self::start_on(true)
        }

        fn start_on(microphone: bool) -> Self {
            let shared = Arc::new(Mutex::new(Shared {
                sample_rate: DEFAULT_SAMPLE_RATE,
                samples: VecDeque::with_capacity(DEFAULT_SAMPLE_RATE as usize),
                tracker: SilenceTracker::default(),
            }));
            let stop = Arc::new(AtomicBool::new(false));
            let sh = Arc::clone(&shared);
            let st = Arc::clone(&stop);
            let worker = std::thread::Builder::new()
                .name("lumap-system-sound".into())
                .spawn(move || run_worker(&sh, &st, microphone))
                .ok();
            Self {
                shared,
                stop,
                worker,
            }
        }
    }

    impl Drop for WindowsSystemSound {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(h) = self.worker.take() {
                let _ = h.join();
            }
        }
    }

    impl SystemSound for WindowsSystemSound {
        fn sample_rate(&self) -> u32 {
            self.shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .sample_rate
        }

        fn read(&mut self, into: &mut Vec<f32>) -> SoundState {
            into.clear();
            let mut g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            into.extend(g.samples.drain(..));
            g.tracker.poll(Instant::now())
        }
    }

    fn read_header(reader: &mut impl Read, stop: &AtomicBool) -> Option<[u8; 16]> {
        let mut hdr = [0u8; 16];
        let mut matched = 0usize;
        while !stop.load(Ordering::Acquire) {
            let mut byte = [0u8; 1];
            reader.read_exact(&mut byte).ok()?;
            if byte[0] == PACKET_MAGIC[matched] {
                hdr[matched] = byte[0];
                matched += 1;
                if matched == 4 {
                    reader.read_exact(&mut hdr[4..16]).ok()?;
                    return Some(hdr);
                }
            } else if byte[0] == PACKET_MAGIC[0] {
                hdr[0] = byte[0];
                matched = 1;
            } else {
                matched = 0;
            }
        }
        None
    }

    fn run_worker(shared: &Mutex<Shared>, stop: &AtomicBool, microphone: bool) {
        let mut pcm_bytes = Vec::new();
        let mut pcm = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let Ok(mut child) = super::super::background("powershell")
                .env("LUMAP_PID", std::process::id().to_string())
                .env("LUMAP_FLOW", if microphone { "1" } else { "0" })
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    WINDOWS_WASAPI_SCRIPT,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            };
            if let Some(stdout) = child.stdout.take() {
                let mut reader = BufReader::new(stdout);
                while !stop.load(Ordering::Acquire) {
                    let Some(hdr_bytes) = read_header(&mut reader, stop) else {
                        break;
                    };
                    let Some(hdr) = parse_packet_header(&hdr_bytes) else {
                        continue;
                    };
                    pcm_bytes.resize(hdr.count * 4, 0);
                    if hdr.count > 0 && reader.read_exact(&mut pcm_bytes).is_err() {
                        break;
                    }
                    pcm.clear();
                    pcm.extend(
                        pcm_bytes
                            .chunks_exact(4)
                            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])),
                    );
                    let mut g = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    g.sample_rate = hdr.sample_rate;
                    g.tracker.observe(hdr.state, &pcm, Instant::now());
                    let max_buf = (hdr.sample_rate as usize) * 2;
                    for &s in &pcm {
                        if g.samples.len() >= max_buf {
                            g.samples.pop_front();
                        }
                        g.samples.push_back(if s.is_finite() { s } else { 0.0 });
                    }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            if stop.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsSystemSound;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn silence_tracker_turns_silent_only_after_quarter_second() {
        let mut tracker = SilenceTracker::default();
        let t0 = Instant::now();
        assert_eq!(tracker.poll(t0), SoundState::Silent);
        assert_eq!(
            tracker.observe(SoundState::Playing, &[0.2, -0.1], t0),
            SoundState::Playing
        );
        // Zero packet within 0.25 s stays Playing.
        assert_eq!(
            tracker.observe(SoundState::Silent, &[], t0 + Duration::from_millis(150)),
            SoundState::Playing
        );
        assert_eq!(
            tracker.poll(t0 + Duration::from_millis(240)),
            SoundState::Playing
        );
        // Past 0.25 s without signal becomes Silent.
        assert_eq!(
            tracker.poll(t0 + Duration::from_millis(260)),
            SoundState::Silent
        );
        // Refused and NoDevice take effect at once.
        assert_eq!(
            tracker.observe(SoundState::Refused, &[], t0 + Duration::from_millis(300)),
            SoundState::Refused
        );
        assert_eq!(
            tracker.observe(SoundState::NoDevice, &[], t0 + Duration::from_millis(400)),
            SoundState::NoDevice
        );
    }

    #[test]
    fn packet_header_parses_valid_and_rejects_bad_magic_or_oversized() {
        let mut hdr = [0u8; 16];
        hdr[0..4].copy_from_slice(&PACKET_MAGIC);
        hdr[4] = 0;
        hdr[8..12].copy_from_slice(&44_100u32.to_le_bytes());
        hdr[12..16].copy_from_slice(&480u32.to_le_bytes());
        assert_eq!(
            parse_packet_header(&hdr),
            Some(PacketHeader {
                state: SoundState::Playing,
                sample_rate: 44_100,
                count: 480,
            })
        );
        hdr[4] = 3;
        assert_eq!(
            parse_packet_header(&hdr).unwrap().state,
            SoundState::Refused
        );
        hdr[0] = b'X';
        assert_eq!(parse_packet_header(&hdr), None);
        hdr[0] = b'L';
        hdr[12..16].copy_from_slice(&(MAX_PACKET_SAMPLES as u32 + 1).to_le_bytes());
        assert_eq!(parse_packet_header(&hdr), None);
    }

    #[test]
    fn fake_system_sound_streams_chunks_and_states() {
        let mut fake = FakeSystemSound::new(44_100);
        assert_eq!(fake.sample_rate(), 44_100);
        let mut buf = Vec::new();
        assert_eq!(fake.read(&mut buf), SoundState::Silent);
        assert!(buf.is_empty());
        fake.push(&[0.25, -0.5], SoundState::Playing);
        fake.push(&[0.1], SoundState::Playing);
        assert_eq!(fake.read(&mut buf), SoundState::Playing);
        assert_eq!(buf, vec![0.25, -0.5, 0.1]);
        fake.set_state(SoundState::Refused);
        assert_eq!(fake.read(&mut buf), SoundState::Refused);
        assert!(buf.is_empty());
    }
}
