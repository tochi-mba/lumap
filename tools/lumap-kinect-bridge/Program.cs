using System;
using System.Collections.Generic;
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
        void Run(WireProtocol wire, CancellationToken ct);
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

        public static Assembly TryLoadKinectAssembly(string strongName, string[] fallbackPaths)
        {
            try
            {
                return Assembly.Load(strongName);
            }
            catch
            {
                // Fall back to explicit GAC and SDK install paths below.
            }

            if (fallbackPaths != null)
            {
                for (int i = 0; i < fallbackPaths.Length; i++)
                {
                    string path = fallbackPaths[i];
                    if (string.IsNullOrEmpty(path))
                    {
                        continue;
                    }
                    try
                    {
                        if (File.Exists(path))
                        {
                            return Assembly.LoadFrom(path);
                        }
                    }
                    catch
                    {
                        // Try next candidate path.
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
            float wallZ = ParseFloat(args, "--wall-z", 2.2f);
            float touchMin = ParseFloat(args, "--touch-min-m", 0.01f);
            float touchMax = ParseFloat(args, "--touch-max-m", 0.03f);
            string sensorChoice = ParseString(args, "--sensor", "auto").ToLowerInvariant();

            BackendCandidate[] candidates = new BackendCandidate[]
            {
                new BackendCandidate("v2", new KinectV2Backend(wallZ, touchMin, touchMax)),
                new BackendCandidate("v1", new KinectV1Backend(wallZ, touchMin, touchMax)),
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

            try
            {
                using (CancellationTokenSource cts = new CancellationTokenSource())
                {
                    Console.CancelKeyPress += delegate(object sender, ConsoleCancelEventArgs e)
                    {
                        e.Cancel = true;
                        cts.Cancel();
                    };

                    using (Timer watchdog = StartParentWatchdog(parentPid, cts))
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
                        active.Run(wire, cts.Token);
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

            return 0;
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
                catch
                {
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

            Console.WriteLine("lumap-kinect-bridge self-test OK (LMDP v1 + TCP framing + OSC BE float).");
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
                        HandleControlLine(line);
                    }
                }
                catch
                {
                    // Closed or redirected stdin ends command reading cleanly.
                }
            });
            reader.IsBackground = true;
            reader.Name = "lumap-kinect-stdin";
            reader.Start();
        }

        private static void HandleControlLine(string rawLine)
        {
            string line = rawLine.Trim();
            if (line.Length == 0)
            {
                return;
            }
            string[] parts = line.Split(new char[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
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
                            cts.Cancel();
                        }
                    }
                }
                catch
                {
                    cts.Cancel();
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
