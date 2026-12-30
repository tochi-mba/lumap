using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Threading;

namespace LumapKinectBridge
{
    public interface IKinectBackend : IDisposable
    {
        string Name { get; }
        string Diagnostic { get; }
        bool RuntimeFound { get; }
        bool TryOpen();
        bool Run(WireProtocol wire, CancellationToken ct);
        void SetTilt(int degrees);
        void SetWallZ(float meters);
    }

    internal sealed class BackendCandidate
    {
        public string Id { get; set; }
        public IKinectBackend Backend { get; set; }

        public BackendCandidate(string id, IKinectBackend backend)
        {
            Id = id;
            Backend = backend;
        }
    }

    internal sealed class TouchRecord
    {
        public string Id { get; set; }
        public float U { get; set; }
        public float V { get; set; }
        public float Dist { get; set; }

        public TouchRecord(string id, float u, float v, float dist)
        {
            Id = id;
            U = u;
            V = v;
            Dist = dist;
        }
    }

    internal static class BridgeHelpers
    {
        public static float Clamp01(float value)
        {
            if (value < 0.0f)
            {
                return 0.0f;
            }
            if (value > 1.0f)
            {
                return 1.0f;
            }
            return value;
        }

        public static bool IsFinite(float value)
        {
            return !float.IsNaN(value) && !float.IsInfinity(value);
        }

        public static float ReadFloatMember(object target, string name, out bool ok)
        {
            ok = false;
            if (target == null)
            {
                return 0.0f;
            }
            Type t = target.GetType();
            PropertyInfo prop = t.GetProperty(name);
            if (prop != null)
            {
                object val = prop.GetValue(target, null);
                if (val != null)
                {
                    ok = true;
                    return Convert.ToSingle(val, CultureInfo.InvariantCulture);
                }
            }
            FieldInfo field = t.GetField(name);
            if (field != null)
            {
                object val = field.GetValue(target);
                if (val != null)
                {
                    ok = true;
                    return Convert.ToSingle(val, CultureInfo.InvariantCulture);
                }
            }
            return 0.0f;
        }

        public static int ReadIntMember(object target, string name, out bool ok)
        {
            ok = false;
            if (target == null)
            {
                return 0;
            }
            Type t = target.GetType();
            PropertyInfo prop = t.GetProperty(name);
            if (prop != null)
            {
                object val = prop.GetValue(target, null);
                if (val != null)
                {
                    ok = true;
                    return Convert.ToInt32(val, CultureInfo.InvariantCulture);
                }
            }
            FieldInfo field = t.GetField(name);
            if (field != null)
            {
                object val = field.GetValue(target);
                if (val != null)
                {
                    ok = true;
                    return Convert.ToInt32(val, CultureInfo.InvariantCulture);
                }
            }
            return 0;
        }

        private static readonly byte[] MicrosoftPublicKeyToken =
            new byte[] { 0x31, 0xbf, 0x38, 0x56, 0xad, 0x36, 0x4e, 0x35 };

        private static bool HasMicrosoftPublicKeyToken(AssemblyName name)
        {
            if (name == null)
            {
                return false;
            }
            byte[] token = name.GetPublicKeyToken();
            if (token == null || token.Length != MicrosoftPublicKeyToken.Length)
            {
                return false;
            }
            for (int i = 0; i < MicrosoftPublicKeyToken.Length; i++)
            {
                if (token[i] != MicrosoftPublicKeyToken[i])
                {
                    return false;
                }
            }
            return true;
        }

        public static Assembly TryLoadKinectAssembly(string strongName, string[] fallbackPaths)
        {
            try
            {
                return Assembly.Load(strongName);
            }
            catch (Exception ex)
            {
                Console.Error.WriteLine("Kinect assembly strong-name load skipped: " + ex.Message);
            }

            if (fallbackPaths != null)
            {
                for (int i = 0; i < fallbackPaths.Length; i++)
                {
                    string path = fallbackPaths[i];
                    if (string.IsNullOrEmpty(path) || !Path.IsPathRooted(path))
                    {
                        continue;
                    }
                    if (!string.Equals(Path.GetFileName(path), "Microsoft.Kinect.dll", StringComparison.OrdinalIgnoreCase))
                    {
                        continue;
                    }
                    try
                    {
                        if (File.Exists(path))
                        {
                            AssemblyName candidateName = AssemblyName.GetAssemblyName(path);
                            if (!string.Equals(candidateName.Name, "Microsoft.Kinect", StringComparison.OrdinalIgnoreCase)
                                || !HasMicrosoftPublicKeyToken(candidateName))
                            {
                                Console.Error.WriteLine(string.Format(
                                    CultureInfo.InvariantCulture,
                                    "Skipped unexpected Kinect assembly: {0}",
                                    path));
                                continue;
                            }
                            return Assembly.LoadFrom(path);
                        }
                    }
                    catch (Exception ex)
                    {
                        Console.Error.WriteLine(string.Format(
                            CultureInfo.InvariantCulture,
                            "Warning: failed to load Kinect assembly '{0}': {1}",
                            path,
                            ex.Message));
                    }
                }
            }
            return null;
        }

        public static void EmitTrackingReleases(
            WireProtocol wire,
            HashSet<string> previousJoints,
            HashSet<string> currentJoints,
            HashSet<string> previousHands,
            HashSet<string> currentHands,
            Dictionary<string, TouchRecord> previousTouches,
            Dictionary<string, TouchRecord> currentTouches,
            bool hadViewer,
            bool hasViewer)
        {
            foreach (string addr in previousJoints)
            {
                if (!currentJoints.Contains(addr))
                {
                    wire.SendOscFloats(addr, 0.0f, 0.0f, 0.0f, 0.0f);
                }
            }
            foreach (string addr in previousHands)
            {
                if (!currentHands.Contains(addr))
                {
                    wire.SendOscFloats(addr, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
                }
            }
            foreach (KeyValuePair<string, TouchRecord> kv in previousTouches)
            {
                if (!currentTouches.ContainsKey(kv.Key))
                {
                    TouchRecord r = kv.Value;
                    wire.SendOscFloats(kv.Key, r.U, r.V, r.Dist, 0.0f);
                }
            }
            if (hadViewer && !hasViewer)
            {
                wire.SendOscFloats("/lumap/bridge/viewer/0", 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
            }
        }
    }

    internal static class Program
    {
        private static readonly object ActiveLock = new object();
        private static IKinectBackend _activeBackend;

        private static int Main(string[] args)
        {
            if (HasFlag(args, "--self-test"))
            {
                return RunSelfTest();
            }

            bool probeOnly = HasFlag(args, "--probe");
            int parentPid = ParseInt(args, "--parent-pid", 0);
            int depthPort = ParseInt(args, "--depth-port", 9470);
            int oscPort = ParseInt(args, "--osc-port", 9471);
            if (!IsValidPort(depthPort))
            {
                Console.Error.WriteLine(string.Format(
                    CultureInfo.InvariantCulture,
                    "Invalid --depth-port {0}. Expected a port between 1 and 65535.",
                    depthPort));
                return 1;
            }
            if (!IsValidPort(oscPort))
            {
                Console.Error.WriteLine(string.Format(
                    CultureInfo.InvariantCulture,
                    "Invalid --osc-port {0}. Expected a port between 1 and 65535.",
                    oscPort));
                return 1;
            }

            float wallZ = Clamp(ParseFloat(args, "--wall-z", 2.2f), 0.5f, 8.0f);
            float touchMin = ParseFloat(args, "--touch-min-m", 0.01f);
            float touchMax = ParseFloat(args, "--touch-max-m", 0.03f);
            if (!BridgeHelpers.IsFinite(touchMin) || touchMin <= 0.0f)
            {
                touchMin = 0.001f;
            }
            if (!BridgeHelpers.IsFinite(touchMax) || touchMax <= 0.0f)
            {
                touchMax = 0.001f;
            }
            if (touchMin > touchMax)
            {
                float swap = touchMin;
                touchMin = touchMax;
                touchMax = swap;
                Console.Error.WriteLine(string.Format(
                    CultureInfo.InvariantCulture,
                    "Adjusted touch distance range so min <= max ({0:0.000}..{1:0.000} m).",
                    touchMin,
                    touchMax));
            }
            string sensorChoice = ParseString(args, "--sensor", "auto").ToLowerInvariant();

            // Probe v1 before v2 so v1 users do not wait 2.5 s for v2 availability timeout.
            BackendCandidate[] candidates = new BackendCandidate[]
            {
                new BackendCandidate("v1", new KinectV1Backend(wallZ, touchMin, touchMax)),
                new BackendCandidate("v2", new KinectV2Backend(wallZ, touchMin, touchMax)),
            };

            List<BackendCandidate> opened = ProbeCandidates(candidates, sensorChoice);
            if (probeOnly)
            {
                return ReportProbe(candidates, opened, sensorChoice);
            }

            if (opened.Count == 0)
            {
                WriteNoSensorError(candidates, sensorChoice);
                DisposeCandidates(candidates);
                return 2;
            }

            if (opened.Count > 1)
            {
                string ids = JoinIds(opened);
                DisposeCandidates(candidates);
                Console.Error.WriteLine(string.Format(
                    CultureInfo.InvariantCulture,
                    "More than one Kinect was detected ({0}). Pass --sensor v1 or --sensor v2 to choose which one to use.",
                    ids));
                return 3;
            }

            IKinectBackend active = opened[0].Backend;
            lock (ActiveLock)
            {
                _activeBackend = active;
            }

            bool ranCleanly = false;
            try
            {
                using (CancellationTokenSource cts = new CancellationTokenSource())
                {
                    ConsoleCancelEventHandler cancelHandler = delegate(object sender, ConsoleCancelEventArgs e)
                    {
                        e.Cancel = true;
                        SafeCancel(cts);
                    };
                    Console.CancelKeyPress += cancelHandler;

                    Timer watchdog = StartParentWatchdog(parentPid, cts);
                    try
                    {
                        using (WireProtocol wire = new WireProtocol(depthPort, oscPort))
                        {
                            StartStdinCommandReader(cts);

                            if (Array.IndexOf(args, "--wall-z") < 0)
                            {
                                Console.Error.WriteLine(string.Format(
                                    CultureInfo.InvariantCulture,
                                    "Using default wall distance {0:0.00} m (pass --wall-z to override).",
                                    wallZ));
                            }
                            Console.Error.WriteLine(string.Format(
                                CultureInfo.InvariantCulture,
                                "lumap-kinect-bridge active: {0} -> TCP {1}, UDP {2}",
                                active.Name,
                                depthPort,
                                oscPort));
                            ranCleanly = active.Run(wire, cts.Token);
                        }
                    }
                    finally
                    {
                        Console.CancelKeyPress -= cancelHandler;
                        if (watchdog != null)
                        {
                            using (ManualResetEvent waitHandle = new ManualResetEvent(false))
                            {
                                if (watchdog.Dispose(waitHandle))
                                {
                                    waitHandle.WaitOne(1000);
                                }
                            }
                        }
                    }
                }
            }
            finally
            {
                lock (ActiveLock)
                {
                    _activeBackend = null;
                }
                DisposeCandidates(candidates);
            }

            return ranCleanly ? 0 : 4;
        }

        private static List<BackendCandidate> ProbeCandidates(BackendCandidate[] candidates, string sensorChoice)
        {
            List<BackendCandidate> opened = new List<BackendCandidate>();
            for (int i = 0; i < candidates.Length; i++)
            {
                BackendCandidate candidate = candidates[i];
                if (sensorChoice != "auto" && sensorChoice != candidate.Id)
                {
                    continue;
                }
                if (candidate.Backend.TryOpen())
                {
                    opened.Add(candidate);
                }
            }
            return opened;
        }

        private static int ReportProbe(
            BackendCandidate[] candidates,
            List<BackendCandidate> opened,
            string sensorChoice)
        {
            for (int i = 0; i < candidates.Length; i++)
            {
                BackendCandidate c = candidates[i];
                if (sensorChoice != "auto" && sensorChoice != c.Id)
                {
                    continue;
                }
                bool isOpen = opened.Contains(c);
                string status = isOpen ? "READY" : (c.Backend.RuntimeFound ? "RUNTIME_OK_NO_SENSOR" : "NO_RUNTIME");
                Console.WriteLine(string.Format(
                    CultureInfo.InvariantCulture,
                    "{0}: {1} ({2})",
                    c.Id,
                    status,
                    c.Backend.Diagnostic));
            }

            bool ready = opened.Count > 0;
            DisposeCandidates(candidates);
            return ready ? 0 : 2;
        }

        private static void WriteNoSensorError(BackendCandidate[] candidates, string sensorChoice)
        {
            string header = sensorChoice == "auto"
                ? "No Kinect v1 (SDK 1.8) or Kinect v2 (SDK 2.0) sensor detected."
                : string.Format(
                    CultureInfo.InvariantCulture,
                    "Requested Kinect sensor '{0}' was not detected.",
                    sensorChoice);
            List<string> details = new List<string>();
            for (int i = 0; i < candidates.Length; i++)
            {
                BackendCandidate c = candidates[i];
                if (sensorChoice != "auto" && sensorChoice != c.Id)
                {
                    continue;
                }
                if (!string.IsNullOrEmpty(c.Backend.Diagnostic))
                {
                    details.Add(c.Id + ": " + c.Backend.Diagnostic);
                }
            }
            if (details.Count > 0)
            {
                Console.Error.WriteLine(header + " " + string.Join(" | ", details.ToArray()));
            }
            else
            {
                Console.Error.WriteLine(header);
            }
        }

        private static void DisposeCandidates(BackendCandidate[] candidates)
        {
            for (int i = 0; i < candidates.Length; i++)
            {
                try
                {
                    candidates[i].Backend.Dispose();
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("Kinect backend dispose failed: " + ex.Message);
                }
            }
        }

        private static string JoinIds(List<BackendCandidate> list)
        {
            string[] ids = new string[list.Count];
            for (int i = 0; i < list.Count; i++)
            {
                ids[i] = list[i].Id;
            }
            return string.Join(", ", ids);
        }

        private static int RunSelfTest()
        {
            // 1. Verify LMDP v1 depth + silhouette header layout byte-for-byte.
            const uint w = 4;
            const uint h = 3;
            const ulong ts = 0x0102030405060708UL;
            byte[] sil = new byte[] { 0, 255, 0, 255, 255, 0, 0, 0, 128, 0, 0, 255 };
            ushort[] depth = new ushort[] { 0, 1000, 0, 2500, 1500, 0, 0, 0, 3000, 0, 0, 4096 };
            byte[] frame = WireProtocol.EncodeDepthFrame(SensorKind.KinectV2, w, h, ts, sil, depth);
            int expectedLen = 32 + 12 + 24;
            if (frame.Length != expectedLen)
            {
                Console.Error.WriteLine("self-test failed: unexpected frame length " + frame.Length);
                return 1;
            }
            if (frame[0] != (byte)'L' || frame[1] != (byte)'M' || frame[2] != (byte)'D' || frame[3] != (byte)'P')
            {
                Console.Error.WriteLine("self-test failed: bad magic");
                return 1;
            }
            if (ReadUInt16LE(frame, 4) != 1 || frame[6] != (byte)SensorKind.KinectV2 || frame[7] != 3)
            {
                Console.Error.WriteLine("self-test failed: bad version/sensor/flags");
                return 1;
            }
            if (ReadUInt32LE(frame, 8) != w || ReadUInt32LE(frame, 12) != h)
            {
                Console.Error.WriteLine("self-test failed: bad dimensions");
                return 1;
            }
            if (ReadUInt64LE(frame, 16) != ts)
            {
                Console.Error.WriteLine("self-test failed: bad timestamp");
                return 1;
            }
            if (ReadUInt32LE(frame, 24) != 12 || ReadUInt32LE(frame, 28) != 24)
            {
                Console.Error.WriteLine("self-test failed: bad payload lengths");
                return 1;
            }
            if (frame[32 + 1] != 255 || ReadUInt16LE(frame, 32 + 12 + 2) != 1000 || ReadUInt16LE(frame, 32 + 12 + 22) != 4096)
            {
                Console.Error.WriteLine("self-test failed: bad silhouette/depth payload");
                return 1;
            }

            // 2. Verify silhouette-only flags and TCP length prefix.
            byte[] silOnly = WireProtocol.EncodeDepthFrame(SensorKind.KinectV1, w, h, 42, sil, null);
            if (silOnly.Length != 32 + 12 || silOnly[6] != (byte)SensorKind.KinectV1 || silOnly[7] != 1 || ReadUInt32LE(silOnly, 28) != 0)
            {
                Console.Error.WriteLine("self-test failed: bad silhouette-only frame");
                return 1;
            }
            byte[] prefixed = WireProtocol.FrameWithLengthPrefix(silOnly);
            if (prefixed.Length != 4 + silOnly.Length || ReadUInt32LE(prefixed, 0) != (uint)silOnly.Length)
            {
                Console.Error.WriteLine("self-test failed: bad TCP length prefix");
                return 1;
            }

            // 3. Verify OSC padding and big-endian float encoding.
            byte[] osc = WireProtocol.EncodeOscFloats("/lumap/bridge/ping", new float[] { 1.0f });
            // "/lumap/bridge/ping" (18 bytes) + NUL -> 20 bytes; ",f" (2 bytes) + NUL -> 4 bytes; float -> 4 bytes.
            if (osc.Length != 28)
            {
                Console.Error.WriteLine("self-test failed: unexpected OSC length " + osc.Length);
                return 1;
            }
            if (osc[20] != (byte)',' || osc[21] != (byte)'f' || osc[22] != 0 || osc[23] != 0)
            {
                Console.Error.WriteLine("self-test failed: bad OSC type tag padding");
                return 1;
            }
            // IEEE 754 1.0f big-endian is 0x3F 0x80 0x00 0x00.
            if (osc[24] != 0x3F || osc[25] != 0x80 || osc[26] != 0x00 || osc[27] != 0x00)
            {
                Console.Error.WriteLine("self-test failed: bad OSC big-endian float");
                return 1;
            }

            // 4. Verify LMCF v1 color frame layout byte-for-byte.
            byte[] rgba = new byte[]
            {
                255, 0, 0, 255, 0, 255, 0, 255,
                0, 0, 255, 255, 10, 20, 30, 255,
            };
            byte[] colorFrame = WireProtocol.EncodeColorFrame(SensorKind.KinectV1, 2, 2, 99, rgba);
            if (colorFrame.Length != WireProtocol.ColorHeaderBytes + 16)
            {
                Console.Error.WriteLine("self-test failed: unexpected color frame length " + colorFrame.Length);
                return 1;
            }
            if (colorFrame[0] != (byte)'L' || colorFrame[1] != (byte)'M' || colorFrame[2] != (byte)'C' || colorFrame[3] != (byte)'F')
            {
                Console.Error.WriteLine("self-test failed: bad color magic");
                return 1;
            }
            if (ReadUInt16LE(colorFrame, 4) != 1 || colorFrame[6] != (byte)SensorKind.KinectV1 || colorFrame[7] != 0)
            {
                Console.Error.WriteLine("self-test failed: bad color header version/sensor");
                return 1;
            }
            if (ReadUInt32LE(colorFrame, 8) != 2 || ReadUInt32LE(colorFrame, 12) != 2 || ReadUInt64LE(colorFrame, 16) != 99)
            {
                Console.Error.WriteLine("self-test failed: bad color dimensions/timestamp");
                return 1;
            }
            for (int i = 0; i < rgba.Length; i++)
            {
                if (colorFrame[WireProtocol.ColorHeaderBytes + i] != rgba[i])
                {
                    Console.Error.WriteLine("self-test failed: bad color payload byte at " + i);
                    return 1;
                }
            }

            // 5. Verify DepthForeground adaptive background, speckle rejection, and closest hand blob.
            const int dfW = 32;
            const int dfH = 24;
            ushort[] dfDepth = new ushort[dfW * dfH];
            byte[] dfPlayer = new byte[dfW * dfH];
            byte[] dfSil = new byte[dfW * dfH];
            for (int i = 0; i < dfDepth.Length; i++)
            {
                dfDepth[i] = 3000;
            }
            DepthForeground df = new DepthForeground();
            for (int f = 0; f < 15; f++)
            {
                df.BuildForegroundMask(dfDepth, dfPlayer, dfSil, dfW, dfH, 2.2f);
            }
            if (df.LastForegroundCount != 0)
            {
                Console.Error.WriteLine("self-test failed: expected 0 background fg pixels, got " + df.LastForegroundCount);
                return 1;
            }
            // Add a 10x8 hand cluster at 1500 mm (x=10..19, y=8..15) and an isolated speck at (2, 2).
            for (int y = 8; y < 16; y++)
            {
                for (int x = 10; x < 20; x++)
                {
                    dfDepth[y * dfW + x] = 1500;
                }
            }
            dfDepth[2 * dfW + 2] = 1400;
            df.BuildForegroundMask(dfDepth, dfPlayer, dfSil, dfW, dfH, 2.2f);
            if (dfSil[2 * dfW + 2] != 0)
            {
                Console.Error.WriteLine("self-test failed: isolated speckle was not rejected");
                return 1;
            }
            if (dfSil[12 * dfW + 15] != 255 || df.LastForegroundCount < 60)
            {
                Console.Error.WriteLine("self-test failed: foreground hand cluster missing");
                return 1;
            }
            float bu, bv, bzM;
            bool bPinch;
            if (!df.FindClosestHandBlob(dfDepth, dfSil, dfW, dfH, 2.2f, out bu, out bv, out bzM, out bPinch))
            {
                Console.Error.WriteLine("self-test failed: closest hand blob not found");
                return 1;
            }
            float expectedU = 14.5f / dfW;
            float expectedV = 11.5f / dfH;
            if (Math.Abs(bu - expectedU) > 0.02f || Math.Abs(bv - expectedV) > 0.02f || Math.Abs(bzM - 1.5f) > 0.02f || bPinch)
            {
                Console.Error.WriteLine("self-test failed: unexpected blob centroid/depth/pinch");
                return 1;
            }

            Console.WriteLine("lumap-kinect-bridge self-test OK (LMDP v1 + LMCF v1 + TCP framing + OSC BE float + DepthForeground).");
            return 0;
        }

        private static ushort ReadUInt16LE(byte[] src, int offset)
        {
            return (ushort)(src[offset] | (src[offset + 1] << 8));
        }

        private static uint ReadUInt32LE(byte[] src, int offset)
        {
            return (uint)(src[offset] | (src[offset + 1] << 8) | (src[offset + 2] << 16) | (src[offset + 3] << 24));
        }

        private static ulong ReadUInt64LE(byte[] src, int offset)
        {
            ulong lo = ReadUInt32LE(src, offset);
            ulong hi = ReadUInt32LE(src, offset + 4);
            return lo | (hi << 32);
        }

        private static void StartStdinCommandReader(CancellationTokenSource cts)
        {
            Thread reader = new Thread(delegate()
            {
                try
                {
                    while (!cts.IsCancellationRequested)
                    {
                        string line = Console.In.ReadLine();
                        if (line == null)
                        {
                            break;
                        }
                        HandleControlLine(line, cts);
                    }
                }
                catch (Exception ex)
                {
                    // Closed or redirected stdin ends command reading cleanly.
                    Console.Error.WriteLine("Kinect bridge stdin reader stopped: " + ex.Message);
                }
            });
            reader.IsBackground = true;
            reader.Name = "lumap-kinect-stdin";
            reader.Start();
        }

        private static void HandleControlLine(string rawLine, CancellationTokenSource cts)
        {
            string line = rawLine.Trim();
            if (line.Length == 0)
            {
                return;
            }
            string[] parts = line.Split(new char[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length >= 1 && string.Equals(parts[0], "QUIT", StringComparison.OrdinalIgnoreCase))
            {
                SafeCancel(cts);
                return;
            }
            if (parts.Length < 2)
            {
                return;
            }
            string verb = parts[0].ToUpperInvariant();
            IKinectBackend target;
            lock (ActiveLock)
            {
                target = _activeBackend;
            }
            if (target == null)
            {
                return;
            }

            if (verb == "TILT")
            {
                int deg;
                if (int.TryParse(parts[1], NumberStyles.Integer, CultureInfo.InvariantCulture, out deg))
                {
                    target.SetTilt(deg);
                }
            }
            else if (verb == "WALL_Z")
            {
                float wallZ;
                if (float.TryParse(parts[1], NumberStyles.Float, CultureInfo.InvariantCulture, out wallZ)
                    && BridgeHelpers.IsFinite(wallZ)
                    && wallZ > 0.1f
                    && wallZ < 20.0f)
                {
                    target.SetWallZ(wallZ);
                }
            }
        }

        private static void SafeCancel(CancellationTokenSource cts)
        {
            try
            {
                cts.Cancel();
            }
            catch (ObjectDisposedException)
            {
            }
        }

        private static bool IsValidPort(int port)
        {
            return port >= 1 && port <= 65535;
        }

        private static float Clamp(float value, float min, float max)
        {
            if (value < min)
            {
                return min;
            }
            if (value > max)
            {
                return max;
            }
            return value;
        }

        private static Timer StartParentWatchdog(int parentPid, CancellationTokenSource cts)
        {
            if (parentPid <= 0)
            {
                return null;
            }

            return new Timer(delegate(object state)
            {
                try
                {
                    using (Process proc = Process.GetProcessById(parentPid))
                    {
                        if (proc.HasExited)
                        {
                            SafeCancel(cts);
                        }
                    }
                }
                catch (ArgumentException)
                {
                    SafeCancel(cts);
                }
                catch (InvalidOperationException)
                {
                    SafeCancel(cts);
                }
                catch (Win32Exception)
                {
                    // Access denied does not mean the parent process exited.
                }
            }, null, 250, 250);
        }

        private static bool HasFlag(string[] args, string flag)
        {
            return Array.IndexOf(args, flag) >= 0;
        }

        private static int ParseInt(string[] args, string flag, int fallback)
        {
            int idx = Array.IndexOf(args, flag);
            int value;
            if (idx >= 0 && idx + 1 < args.Length
                && int.TryParse(args[idx + 1], NumberStyles.Integer, CultureInfo.InvariantCulture, out value))
            {
                return value;
            }
            return fallback;
        }

        private static float ParseFloat(string[] args, string flag, float fallback)
        {
            int idx = Array.IndexOf(args, flag);
            float value;
            if (idx >= 0 && idx + 1 < args.Length
                && float.TryParse(args[idx + 1], NumberStyles.Float, CultureInfo.InvariantCulture, out value)
                && BridgeHelpers.IsFinite(value))
            {
                return value;
            }
            return fallback;
        }

        private static string ParseString(string[] args, string flag, string fallback)
        {
            int idx = Array.IndexOf(args, flag);
            if (idx >= 0 && idx + 1 < args.Length && !string.IsNullOrWhiteSpace(args[idx + 1]))
            {
                return args[idx + 1];
            }
            return fallback;
        }
    }
}
