using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Threading;

namespace LumapKinectBridge
{
    /// <summary>
    /// Kinect v1 (Xbox 360 / Microsoft 1414) backend using reflection against
    /// Kinect for Windows SDK v1.8 (<c>Microsoft.Kinect.dll</c> v1.8.0.0).
    /// </summary>
    public sealed class KinectV1Backend : IKinectBackend
    {
        public const int DepthWidth = 640;
        public const int DepthHeight = 480;
        private const int MaxBodies = 6;
        private const int MaxJoints = 20;
        private const int JointSpine = 1;
        private const int JointShoulderCenter = 2;
        private const int JointHead = 3;
        private const int JointHandLeft = 7;
        private const int JointHandRight = 11;
        private const long SeatedSwitchDelayMs = 1500;
        private const int MinTiltDegrees = -27;
        private const int MaxTiltDegrees = 27;
        private const long TiltCooldownMs = 1200;
        private const long ColorSendIntervalMs = 50;
        private const int MaxConsecutiveReadErrors = 30;
        private const long HealthCheckIntervalMs = 250;
        private const long InitializingGraceMs = 5000;

        private const string AssemblyStrongName =
            "Microsoft.Kinect, Version=1.8.0.0, Culture=neutral, PublicKeyToken=31bf3856ad364e35";

        private readonly object _controlLock = new object();
        private readonly float _touchMinM;
        private readonly float _touchMaxM;
        private readonly Stopwatch _tiltClock;
        private readonly Stopwatch _noSkelClock = new Stopwatch();
        private readonly DepthForeground _depthForeground = new DepthForeground();
        private bool _noSkelTimerRunning;
        private bool _isSeatedMode;
        private bool _tiltSentOnce;
        private bool _tiltBusy;
        private bool _hasPendingTilt;
        private int _pendingTilt;
        private bool _disposed;
        private float _wallPlaneZM;

        private Assembly _sdkAssembly;
        private object _sensor;
        private object _depthStream;
        private object _colorStream;
        private object _skeletonStream;
        private object _coordinateMapper;
        private object _depthFormatValue;
        private object _colorFormatValue;
        private object _trackingModeSeated;
        private Type _skeletonType;

        private MethodInfo _depthOpenNextFrame;
        private MethodInfo _depthCopyPixelData;
        private MethodInfo _colorOpenNextFrame;
        private MethodInfo _colorCopyPixelData;
        private MethodInfo _skelOpenNextFrame;
        private MethodInfo _skelCopyData;
        private MethodInfo _mapSkeletonToDepth;
        private MethodInfo _mapSkeletonToColor;
        private PropertyInfo _statusProp;
        private PropertyInfo _trackingModeProp;
        private PropertyInfo _skelArrayLengthProp;
        private PropertyInfo _skelTrackingStateProp;
        private PropertyInfo _skelJointsProp;
        private PropertyInfo _jointTypeProp;
        private PropertyInfo _jointTrackingStateProp;
        private PropertyInfo _jointPositionProp;
        private PropertyInfo _elevationAngleProp;

        public string Diagnostic { get; private set; }
        public bool RuntimeFound { get; private set; }

        public string Name
        {
            get { return "Kinect v1 (640x480, SDK v1.8)"; }
        }

        public KinectV1Backend(float wallPlaneZM, float touchMinM, float touchMaxM)
        {
            _wallPlaneZM = wallPlaneZM;
            _touchMinM = touchMinM;
            _touchMaxM = touchMaxM;
            _tiltClock = Stopwatch.StartNew();
            Diagnostic = "Not probed yet.";
        }

        public void SetWallZ(float meters)
        {
            if (!BridgeHelpers.IsFinite(meters) || meters <= 0.1f || meters >= 20.0f) return;
            lock (_controlLock) { _wallPlaneZM = meters; }
        }

        public void SetTilt(int degrees)
        {
            int clamped = degrees < MinTiltDegrees ? MinTiltDegrees : (degrees > MaxTiltDegrees ? MaxTiltDegrees : degrees);
            lock (_controlLock)
            {
                if (_disposed || _sensor == null || _elevationAngleProp == null) return;
                if (_tiltBusy || (_tiltSentOnce && _tiltClock.ElapsedMilliseconds < TiltCooldownMs))
                {
                    _pendingTilt = clamped;
                    _hasPendingTilt = true;
                    return;
                }
                ScheduleTiltLocked(clamped);
            }
        }

        private void FlushPendingTilt()
        {
            lock (_controlLock)
            {
                if (_disposed || !_hasPendingTilt || _tiltBusy || _sensor == null || _elevationAngleProp == null) return;
                if (_tiltSentOnce && _tiltClock.ElapsedMilliseconds < TiltCooldownMs) return;
                ScheduleTiltLocked(_pendingTilt);
            }
        }

        private void ScheduleTiltLocked(int clamped)
        {
            if (_disposed || _sensor == null || _elevationAngleProp == null) return;
            _hasPendingTilt = false;
            _tiltBusy = true;
            _tiltSentOnce = true;
            _tiltClock.Restart();
            object sensor = _sensor;
            PropertyInfo prop = _elevationAngleProp;
            ThreadPool.QueueUserWorkItem(delegate(object state)
            {
                lock (_controlLock)
                {
                    if (_disposed || _sensor != sensor)
                    {
                        _tiltBusy = false;
                        return;
                    }
                }
                try { prop.SetValue(sensor, clamped, null); }
                catch (Exception ex)
                {
                    Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                    Console.Error.WriteLine(string.Format(CultureInfo.InvariantCulture, "Kinect v1 tilt to {0} deg ignored: {1}", clamped, inner.Message));
                }
                finally { lock (_controlLock) { _tiltBusy = false; _tiltClock.Restart(); } }
            });
        }

        public bool TryOpen()
        {
            string programFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            string programFilesX86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
            string[] fallbackPaths = new string[]
            {
                @"C:\Windows\Microsoft.NET\assembly\GAC_MSIL\Microsoft.Kinect\v4.0_1.8.0.0__31bf3856ad364e35\Microsoft.Kinect.dll",
                string.IsNullOrEmpty(programFiles)
                    ? string.Empty
                    : Path.Combine(programFiles, "Microsoft SDKs", "Kinect", "v1.8", "Assemblies", "Microsoft.Kinect.dll"),
                string.IsNullOrEmpty(programFilesX86)
                    ? string.Empty
                    : Path.Combine(programFilesX86, "Microsoft SDKs", "Kinect", "v1.8", "Assemblies", "Microsoft.Kinect.dll"),
            };

            _sdkAssembly = BridgeHelpers.TryLoadKinectAssembly(AssemblyStrongName, fallbackPaths);
            if (_sdkAssembly == null)
            {
                RuntimeFound = false;
                Diagnostic = "Kinect for Windows SDK v1.8 runtime (Microsoft.Kinect 1.8) is not installed.";
                return false;
            }

            Type sensorType = _sdkAssembly.GetType("Microsoft.Kinect.KinectSensor", false);
            if (sensorType == null)
            {
                RuntimeFound = false;
                Diagnostic = "Microsoft.Kinect 1.8 assembly is missing KinectSensor.";
                return false;
            }

            RuntimeFound = true;
            PropertyInfo sensorsProp = sensorType.GetProperty("KinectSensors", BindingFlags.Public | BindingFlags.Static);
            IEnumerable sensors = sensorsProp != null ? sensorsProp.GetValue(null, null) as IEnumerable : null;
            if (sensors == null)
            {
                Diagnostic = "Kinect v1 sensor list could not be read.";
                return false;
            }

            Stopwatch initClock = Stopwatch.StartNew();
            while (true)
            {
                List<string> notes = new List<string>();
                int seen = 0;
                bool initializing = false;
                foreach (object candidate in sensors)
                {
                    if (candidate == null)
                    {
                        continue;
                    }
                    seen++;
                    PropertyInfo statusProp = candidate.GetType().GetProperty("Status");
                    object statusObj = statusProp != null ? statusProp.GetValue(candidate, null) : null;
                    string statusText = statusObj != null ? statusObj.ToString() : "Unknown";
                    if (statusText == "Connected")
                    {
                        lock (_controlLock)
                        {
                            _sensor = candidate;
                            _statusProp = statusProp;
                            _elevationAngleProp = candidate.GetType().GetProperty("ElevationAngle");
                        }
                        Diagnostic = "Kinect v1 sensor connected (640x480).";
                        return true;
                    }
                    if (statusText == "Initializing")
                    {
                        initializing = true;
                    }
                    notes.Add(ExplainStatus(statusText));
                }

                if (initializing && initClock.ElapsedMilliseconds < InitializingGraceMs)
                {
                    Thread.Sleep(200);
                    continue;
                }

                if (seen == 0) Diagnostic = "Kinect SDK v1.8 is installed, but no Kinect v1 sensor is plugged in.";
                else Diagnostic = string.Join("; ", notes.ToArray());
                return false;
            }
        }

        public bool Run(WireProtocol wire, CancellationToken ct)
        {
            if (_sensor == null || _sdkAssembly == null || !StartStreams()) return false;

            int px = DepthWidth * DepthHeight;
            short[] rawDepth = new short[px];
            byte[] playerMask = new byte[px];
            byte[] silhouette = new byte[px];
            ushort[] depthMm = new ushort[px];
            byte[] rawColor = new byte[px * 4];
            byte[] rgbaColor = new byte[px * 4];
            Array skeletons = null;
            bool hasDepthFrame = false;

            HashSet<string> prevJoints = new HashSet<string>();
            HashSet<string> prevHands = new HashSet<string>();
            Dictionary<string, TouchRecord> prevTouches = new Dictionary<string, TouchRecord>();
            bool hadViewer = false;

            Stopwatch clock = Stopwatch.StartNew();
            Stopwatch initGraceClock = new Stopwatch();
            bool initGraceRunning = false;
            long lastPingMs = -500;
            long lastHealthMs = 0;
            long lastColorSentMs = -ColorSendIntervalMs;
            int consecutiveErrors = 0;

            while (!ct.IsCancellationRequested)
            {
                FlushPendingTilt();

                long nowMs = clock.ElapsedMilliseconds;
                if (nowMs - lastHealthMs >= HealthCheckIntervalMs || consecutiveErrors > 0)
                {
                    lastHealthMs = nowMs;
                    string statusText = ReadSensorStatus();
                    if (statusText == "Connected")
                    {
                        initGraceRunning = false;
                        initGraceClock.Reset();
                    }
                    else if (statusText == "Initializing")
                    {
                        if (!initGraceRunning)
                        {
                            initGraceClock.Restart();
                            initGraceRunning = true;
                        }
                        else if (initGraceClock.ElapsedMilliseconds >= InitializingGraceMs)
                        {
                            Console.Error.WriteLine("Kinect v1 disconnected or unhealthy: " + ExplainStatus(statusText));
                            return false;
                        }
                    }
                    else
                    {
                        Console.Error.WriteLine("Kinect v1 disconnected or unhealthy: " + ExplainStatus(statusText));
                        return false;
                    }
                }

                bool didWork = false;
                bool depthError;
                if (ProcessDepthFrame(wire, clock, rawDepth, playerMask, silhouette, depthMm, out depthError))
                {
                    didWork = true;
                    hasDepthFrame = true;
                    consecutiveErrors = 0;
                }
                else if (depthError && ++consecutiveErrors >= MaxConsecutiveReadErrors)
                {
                    Console.Error.WriteLine(string.Format(CultureInfo.InvariantCulture, "Kinect v1 stopped after {0} consecutive read errors.", consecutiveErrors));
                    return false;
                }

                if (ProcessColorFrame(wire, clock, rawColor, rgbaColor, ref lastColorSentMs)) didWork = true;

                bool skelError;
                if (ProcessSkeletonFrame(wire, depthMm, silhouette, hasDepthFrame, ref skeletons, ref prevJoints, ref prevHands, ref prevTouches, ref hadViewer, out skelError))
                {
                    didWork = true;
                    consecutiveErrors = 0;
                }
                else if (skelError && ++consecutiveErrors >= MaxConsecutiveReadErrors)
                {
                    Console.Error.WriteLine(string.Format(CultureInfo.InvariantCulture, "Kinect v1 stopped after {0} consecutive read errors.", consecutiveErrors));
                    return false;
                }

                nowMs = clock.ElapsedMilliseconds;
                if (nowMs - lastPingMs >= 500)
                {
                    wire.SendOscFloats("/lumap/bridge/ping", 1.0f);
                    lastPingMs = nowMs;
                }
                if (!didWork) Thread.Sleep(5);
            }
            return true;
        }

        private string ReadSensorStatus()
        {
            object sensor;
            PropertyInfo statusProp;
            lock (_controlLock)
            {
                sensor = _sensor;
                statusProp = _statusProp;
            }
            if (sensor == null || statusProp == null)
            {
                return "Disconnected";
            }
            try
            {
                object statusObj = statusProp.GetValue(sensor, null);
                return statusObj != null ? statusObj.ToString() : "Unknown";
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 status check failed: " + inner.Message);
                return "Error";
            }
        }

        public void Dispose()
        {
            object sensorToStop;
            lock (_controlLock)
            {
                _disposed = true;
                _hasPendingTilt = false;
                sensorToStop = _sensor;
                _sensor = null;
                _elevationAngleProp = null;
            }
            if (sensorToStop != null)
            {
                try
                {
                    MethodInfo stopMethod = sensorToStop.GetType().GetMethod("Stop", Type.EmptyTypes);
                    if (stopMethod != null) stopMethod.Invoke(sensorToStop, null);
                }
                catch (Exception ex)
                {
                    Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                    Console.Error.WriteLine("Kinect v1 Stop failed: " + inner.Message);
                }
                IDisposable disp = sensorToStop as IDisposable;
                if (disp != null)
                {
                    try { disp.Dispose(); }
                    catch (Exception ex) { Console.Error.WriteLine("Kinect v1 Dispose failed: " + ex.Message); }
                }
            }
            _depthStream = null;
            _colorStream = null;
            _colorOpenNextFrame = null;
            _colorCopyPixelData = null;
            _colorFormatValue = null;
            _mapSkeletonToColor = null;
            _skeletonStream = null;
            _trackingModeProp = null;
            _trackingModeSeated = null;
            _isSeatedMode = false;
            _noSkelTimerRunning = false;
            _coordinateMapper = null;
        }

        private bool StartStreams()
        {
            try
            {
                Type sensorType = _sensor.GetType();
                _depthStream = sensorType.GetProperty("DepthStream").GetValue(_sensor, null);
                _skeletonStream = sensorType.GetProperty("SkeletonStream").GetValue(_sensor, null);
                _coordinateMapper = sensorType.GetProperty("CoordinateMapper").GetValue(_sensor, null);

                Type depthFormatType = _sdkAssembly.GetType("Microsoft.Kinect.DepthImageFormat", true);
                _depthFormatValue = Enum.Parse(depthFormatType, "Resolution640x480Fps30");
                MethodInfo depthEnable = _depthStream.GetType().GetMethod("Enable", new Type[] { depthFormatType });
                depthEnable.Invoke(_depthStream, new object[] { _depthFormatValue });

                EnableSkeletonStreamWithSmoothing();
                ConfigureSkeletonNearAndTrackingMode();

                _depthOpenNextFrame = _depthStream.GetType().GetMethod("OpenNextFrame", new Type[] { typeof(int) });
                _skelOpenNextFrame = _skeletonStream.GetType().GetMethod("OpenNextFrame", new Type[] { typeof(int) });

                Type skelPointType = _sdkAssembly.GetType("Microsoft.Kinect.SkeletonPoint", true);
                _mapSkeletonToDepth = _coordinateMapper.GetType().GetMethod(
                    "MapSkeletonPointToDepthPoint",
                    new Type[] { skelPointType, depthFormatType });

                _skeletonType = _sdkAssembly.GetType("Microsoft.Kinect.Skeleton", true);
                _skelTrackingStateProp = _skeletonType.GetProperty("TrackingState");
                _skelJointsProp = _skeletonType.GetProperty("Joints");

                Type jointType = _sdkAssembly.GetType("Microsoft.Kinect.Joint", true);
                _jointTypeProp = jointType.GetProperty("JointType");
                _jointTrackingStateProp = jointType.GetProperty("TrackingState");
                _jointPositionProp = jointType.GetProperty("Position");

                try
                {
                    PropertyInfo colorStreamProp = sensorType.GetProperty("ColorStream");
                    if (colorStreamProp != null)
                    {
                        _colorStream = colorStreamProp.GetValue(_sensor, null);
                        Type colorFormatType = _sdkAssembly.GetType("Microsoft.Kinect.ColorImageFormat", false);
                        if (_colorStream != null && colorFormatType != null)
                        {
                            object rgbFmt = Enum.Parse(colorFormatType, "RgbResolution640x480Fps30");
                            MethodInfo colorEnable = _colorStream.GetType().GetMethod("Enable", new Type[] { colorFormatType });
                            colorEnable.Invoke(_colorStream, new object[] { rgbFmt });
                            _colorOpenNextFrame = _colorStream.GetType().GetMethod("OpenNextFrame", new Type[] { typeof(int) });
                            _colorFormatValue = rgbFmt;
                            _mapSkeletonToColor = _coordinateMapper.GetType().GetMethod(
                                "MapSkeletonPointToColorPoint",
                                new Type[] { skelPointType, colorFormatType });
                        }
                    }
                }
                catch (Exception ex)
                {
                    Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                    Console.Error.WriteLine("Kinect v1 color stream unavailable (depth still active): " + inner.Message);
                    _colorStream = null;
                    _colorOpenNextFrame = null;
                    _colorFormatValue = null;
                    _mapSkeletonToColor = null;
                }

                MethodInfo startMethod = sensorType.GetMethod("Start", Type.EmptyTypes);
                startMethod.Invoke(_sensor, null);
                return true;
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Diagnostic = "Failed to start Kinect v1 streams: " + inner.Message;
                Console.Error.WriteLine(Diagnostic);
                return false;
            }
        }

        private void EnableSkeletonStreamWithSmoothing()
        {
            try
            {
                Type smoothType = _sdkAssembly.GetType("Microsoft.Kinect.TransformSmoothParameters", false);
                if (smoothType != null)
                {
                    MethodInfo skelEnableSmooth = _skeletonStream.GetType().GetMethod("Enable", new Type[] { smoothType });
                    if (skelEnableSmooth != null)
                    {
                        object sp = Activator.CreateInstance(smoothType);
                        SetFloatMember(smoothType, sp, "Smoothing", 0.5f);
                        SetFloatMember(smoothType, sp, "Correction", 0.5f);
                        SetFloatMember(smoothType, sp, "Prediction", 0.5f);
                        SetFloatMember(smoothType, sp, "JitterRadius", 0.05f);
                        SetFloatMember(smoothType, sp, "MaxDeviationRadius", 0.04f);
                        skelEnableSmooth.Invoke(_skeletonStream, new object[] { sp });
                        return;
                    }
                }
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 smooth skeleton enable failed, falling back to default: " + inner.Message);
            }
            MethodInfo skelEnable = _skeletonStream.GetType().GetMethod("Enable", Type.EmptyTypes);
            skelEnable.Invoke(_skeletonStream, null);
        }

        private static void SetFloatMember(Type type, object target, string name, float value)
        {
            PropertyInfo prop = type.GetProperty(name);
            if (prop != null && prop.CanWrite) { prop.SetValue(target, value, null); return; }
            FieldInfo field = type.GetField(name);
            if (field != null) field.SetValue(target, value);
        }

        private void ConfigureSkeletonNearAndTrackingMode()
        {
            try
            {
                PropertyInfo nearProp = _skeletonStream.GetType().GetProperty("EnableTrackingInNearRange");
                if (nearProp != null && nearProp.CanWrite) nearProp.SetValue(_skeletonStream, true, null);
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 EnableTrackingInNearRange unavailable: " + inner.Message);
            }
            try
            {
                _trackingModeProp = _skeletonStream.GetType().GetProperty("TrackingMode");
                Type trackingModeType = _sdkAssembly.GetType("Microsoft.Kinect.SkeletonTrackingMode", false);
                if (_trackingModeProp != null && trackingModeType != null) _trackingModeSeated = Enum.Parse(trackingModeType, "Seated");
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 TrackingMode lookup unavailable: " + inner.Message);
                _trackingModeProp = null;
                _trackingModeSeated = null;
            }
        }

        private bool ProcessDepthFrame(
            WireProtocol wire,
            Stopwatch clock,
            short[] rawDepth,
            byte[] playerMask,
            byte[] silhouette,
            ushort[] depthMm,
            out bool hadError)
        {
            hadError = false;
            object frame = null;
            try
            {
                frame = _depthOpenNextFrame.Invoke(_depthStream, new object[] { 50 });
                if (frame == null)
                {
                    return false;
                }
                if (_depthCopyPixelData == null)
                {
                    _depthCopyPixelData = frame.GetType().GetMethod("CopyPixelDataTo", new Type[] { typeof(short[]) });
                }
                _depthCopyPixelData.Invoke(frame, new object[] { rawDepth });

                int px = rawDepth.Length;
                for (int i = 0; i < px; i++)
                {
                    short raw = rawDepth[i];
                    int depth = ((ushort)raw) >> 3;
                    bool validDepth = depth >= 400 && depth < 8000;
                    int playerIndex = validDepth ? (raw & 7) : 0;
                    playerMask[i] = playerIndex > 0 ? (byte)255 : (byte)0;
                    depthMm[i] = validDepth ? (ushort)depth : (ushort)0;
                }

                float wallZ;
                lock (_controlLock)
                {
                    wallZ = _wallPlaneZM;
                }
                _depthForeground.BuildForegroundMask(depthMm, playerMask, silhouette, DepthWidth, DepthHeight, wallZ);

                ulong tsMs = (ulong)clock.ElapsedMilliseconds;
                wire.SendDepthFrame(SensorKind.KinectV1, DepthWidth, DepthHeight, tsMs, silhouette, depthMm);
                return true;
            }
            catch (Exception ex)
            {
                hadError = true;
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 depth frame error: " + inner.Message);
                return false;
            }
            finally { IDisposable disp = frame as IDisposable; if (disp != null) disp.Dispose(); }
        }

        private bool ProcessColorFrame(
            WireProtocol wire,
            Stopwatch clock,
            byte[] rawColor,
            byte[] rgbaColor,
            ref long lastColorSentMs)
        {
            if (_colorStream == null || _colorOpenNextFrame == null) return false;
            object frame = null;
            try
            {
                frame = _colorOpenNextFrame.Invoke(_colorStream, new object[] { 0 });
                if (frame == null) return false;
                long nowMs = clock.ElapsedMilliseconds;
                if (nowMs - lastColorSentMs < ColorSendIntervalMs) return true;
                if (_colorCopyPixelData == null) _colorCopyPixelData = frame.GetType().GetMethod("CopyPixelDataTo", new Type[] { typeof(byte[]) });
                if (_colorCopyPixelData == null) return false;
                _colorCopyPixelData.Invoke(frame, new object[] { rawColor });
                int len = rawColor.Length;
                for (int j = 0; j < len; j += 4)
                {
                    rgbaColor[j] = rawColor[j + 2];
                    rgbaColor[j + 1] = rawColor[j + 1];
                    rgbaColor[j + 2] = rawColor[j];
                    rgbaColor[j + 3] = 255;
                }
                wire.SendColorFrame(SensorKind.KinectV1, DepthWidth, DepthHeight, (ulong)nowMs, rgbaColor);
                lastColorSentMs = nowMs;
                return true;
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 color frame error: " + inner.Message);
                return false;
            }
            finally { IDisposable disp = frame as IDisposable; if (disp != null) disp.Dispose(); }
        }

        private bool ProcessSkeletonFrame(
            WireProtocol wire,
            ushort[] depthMm,
            byte[] silhouette,
            bool hasDepthFrame,
            ref Array skeletons,
            ref HashSet<string> prevJoints,
            ref HashSet<string> prevHands,
            ref Dictionary<string, TouchRecord> prevTouches,
            ref bool hadViewer,
            out bool hadError)
        {
            hadError = false;
            object frame = null;
            try
            {
                frame = _skelOpenNextFrame.Invoke(_skeletonStream, new object[] { 0 });
                if (frame == null)
                {
                    return false;
                }
                if (_skelArrayLengthProp == null)
                {
                    _skelArrayLengthProp = frame.GetType().GetProperty("SkeletonArrayLength");
                }
                int len = (int)_skelArrayLengthProp.GetValue(frame, null);
                if (len <= 0)
                {
                    HashSet<string> emptyJoints = new HashSet<string>();
                    HashSet<string> emptyHands = new HashSet<string>();
                    Dictionary<string, TouchRecord> emptyTouches = new Dictionary<string, TouchRecord>();
                    BridgeHelpers.EmitTrackingReleases(wire, prevJoints, emptyJoints, prevHands, emptyHands, prevTouches, emptyTouches, hadViewer, false);
                    prevJoints = emptyJoints;
                    prevHands = emptyHands;
                    prevTouches = emptyTouches;
                    hadViewer = false;
                    return true;
                }
                if (skeletons == null || skeletons.Length != len)
                {
                    skeletons = Array.CreateInstance(_skeletonType, len);
                }
                if (_skelCopyData == null)
                {
                    _skelCopyData = frame.GetType().GetMethod("CopySkeletonDataTo", new Type[] { skeletons.GetType() });
                }
                _skelCopyData.Invoke(frame, new object[] { skeletons });

                float wallZ;
                lock (_controlLock)
                {
                    wallZ = _wallPlaneZM;
                }

                HashSet<string> curJoints = new HashSet<string>();
                HashSet<string> curHands = new HashSet<string>();
                Dictionary<string, TouchRecord> curTouches = new Dictionary<string, TouchRecord>();
                bool hasViewer = false;
                int bodySlot = 0;

                for (int i = 0; i < skeletons.Length && bodySlot < MaxBodies; i++)
                {
                    object skel = skeletons.GetValue(i);
                    if (skel == null)
                    {
                        continue;
                    }
                    object state = _skelTrackingStateProp.GetValue(skel, null);
                    if (state == null || state.ToString() != "Tracked")
                    {
                        continue;
                    }
                    EmitSkeleton(wire, skel, bodySlot, wallZ, curJoints, curHands, curTouches, ref hasViewer);
                    bodySlot++;
                }

                if (bodySlot == 0)
                {
                    UpdateNoSkeletonModeAndBlob(wire, depthMm, silhouette, hasDepthFrame, wallZ, curHands, curTouches);
                }
                else
                {
                    _noSkelTimerRunning = false;
                    _noSkelClock.Reset();
                }

                BridgeHelpers.EmitTrackingReleases(wire, prevJoints, curJoints, prevHands, curHands, prevTouches, curTouches, hadViewer, hasViewer);
                prevJoints = curJoints;
                prevHands = curHands;
                prevTouches = curTouches;
                hadViewer = hasViewer;
                return true;
            }
            catch (Exception ex)
            {
                hadError = true;
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 skeleton frame error: " + inner.Message);
                return false;
            }
            finally { IDisposable disp = frame as IDisposable; if (disp != null) disp.Dispose(); }
        }

        private void UpdateNoSkeletonModeAndBlob(
            WireProtocol wire,
            ushort[] depthMm,
            byte[] silhouette,
            bool hasDepthFrame,
            float wallZ,
            HashSet<string> curHands,
            Dictionary<string, TouchRecord> curTouches)
        {
            if (_depthForeground.LastForegroundCount > 0)
            {
                if (!_noSkelTimerRunning) { _noSkelClock.Restart(); _noSkelTimerRunning = true; }
                else if (!_isSeatedMode && _noSkelClock.ElapsedMilliseconds > SeatedSwitchDelayMs) TrySwitchToSeatedMode();
            }
            else { _noSkelTimerRunning = false; _noSkelClock.Reset(); }

            if (!hasDepthFrame) return;
            float bu, bv, bzM;
            bool bPinch;
            if (!_depthForeground.FindClosestHandBlob(depthMm, silhouette, DepthWidth, DepthHeight, wallZ, out bu, out bv, out bzM, out bPinch)) return;

            const string blobHandAddr = "/lumap/bridge/body/0/hand/0";
            wire.SendOscFloats(blobHandAddr, bu, bv, bPinch ? 1.0f : 0.0f, bzM, 0.7f);
            curHands.Add(blobHandAddr);
            float blobDist = Math.Abs(bzM - wallZ);
            if (bzM > 0.0f && blobDist <= Math.Max(_touchMaxM, 0.14f))
            {
                const string blobTouchAddr = "/lumap/bridge/touch/v1-blob-0";
                wire.SendOscFloats(blobTouchAddr, bu, bv, blobDist, 1.0f);
                curTouches[blobTouchAddr] = new TouchRecord(blobTouchAddr, bu, bv, blobDist);
            }
        }

        private void TrySwitchToSeatedMode()
        {
            if (_trackingModeProp == null || _trackingModeSeated == null || _skeletonStream == null)
            {
                _isSeatedMode = true;
                return;
            }
            try
            {
                _trackingModeProp.SetValue(_skeletonStream, _trackingModeSeated, null);
                _isSeatedMode = true;
                Console.Error.WriteLine("Kinect v1 switched SkeletonStream.TrackingMode to Seated.");
            }
            catch (Exception ex)
            {
                _isSeatedMode = true;
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v1 failed to switch to Seated mode: " + inner.Message);
            }
        }

        private bool MapJointToUV(object pos, out float u, out float v)
        {
            u = 0.0f;
            v = 0.0f;
            if (_colorStream != null && _mapSkeletonToColor != null && _colorFormatValue != null)
            {
                try
                {
                    object colorPt = _mapSkeletonToColor.Invoke(_coordinateMapper, new object[] { pos, _colorFormatValue });
                    bool okCx, okCy;
                    int cx = BridgeHelpers.ReadIntMember(colorPt, "X", out okCx);
                    int cy = BridgeHelpers.ReadIntMember(colorPt, "Y", out okCy);
                    if (okCx && okCy)
                    {
                        u = BridgeHelpers.Clamp01((float)cx / DepthWidth);
                        v = BridgeHelpers.Clamp01((float)cy / DepthHeight);
                        return true;
                    }
                }
                catch (Exception ex)
                {
                    Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                    Console.Error.WriteLine("Kinect v1 MapSkeletonPointToColorPoint failed: " + inner.Message);
                }
            }

            object depthPt = _mapSkeletonToDepth.Invoke(_coordinateMapper, new object[] { pos, _depthFormatValue });
            bool okDx, okDy;
            int dx = BridgeHelpers.ReadIntMember(depthPt, "X", out okDx);
            int dy = BridgeHelpers.ReadIntMember(depthPt, "Y", out okDy);
            if (!okDx || !okDy)
            {
                return false;
            }
            u = BridgeHelpers.Clamp01((float)dx / DepthWidth);
            v = BridgeHelpers.Clamp01((float)dy / DepthHeight);
            return true;
        }

        private bool TryReadTorsoZ(IEnumerable joints, out float torsoZ)
        {
            torsoZ = 0.0f;
            bool hasShoulderCenter = false;
            bool hasSpine = false;
            foreach (object joint in joints)
            {
                if (joint == null) continue;
                object tsObj = _jointTrackingStateProp.GetValue(joint, null);
                if (tsObj == null || tsObj.ToString() == "NotTracked") continue;
                object rawJointType = _jointTypeProp.GetValue(joint, null);
                if (rawJointType == null) continue;
                int idx = Convert.ToInt32(rawJointType, CultureInfo.InvariantCulture);
                if (idx != JointShoulderCenter && (idx != JointSpine || hasShoulderCenter)) continue;
                bool okTz;
                float tz = BridgeHelpers.ReadFloatMember(_jointPositionProp.GetValue(joint, null), "Z", out okTz);
                if (!okTz || !BridgeHelpers.IsFinite(tz) || tz <= 0.0f) continue;
                torsoZ = tz;
                if (idx == JointShoulderCenter) hasShoulderCenter = true;
                else hasSpine = true;
            }
            return hasShoulderCenter || hasSpine;
        }

        private void EmitSkeleton(
            WireProtocol wire,
            object skel,
            int bodySlot,
            float wallZ,
            HashSet<string> curJoints,
            HashSet<string> curHands,
            Dictionary<string, TouchRecord> curTouches,
            ref bool hasViewer)
        {
            IEnumerable joints = _skelJointsProp.GetValue(skel, null) as IEnumerable;
            if (joints == null) return;
            float torsoZ;
            bool hasTorsoZ = TryReadTorsoZ(joints, out torsoZ);

            foreach (object joint in joints)
            {
                if (joint == null) continue;
                object trackStateObj = _jointTrackingStateProp.GetValue(joint, null);
                if (trackStateObj == null) continue;
                string trackState = trackStateObj.ToString();
                if (trackState == "NotTracked") continue;
                float conf = trackState == "Tracked" ? 1.0f : 0.5f;
                object rawJointType = _jointTypeProp.GetValue(joint, null);
                if (rawJointType == null) continue;
                int jointIdx = Convert.ToInt32(rawJointType, CultureInfo.InvariantCulture);
                if (jointIdx < 0 || jointIdx >= MaxJoints) continue;

                object pos = _jointPositionProp.GetValue(joint, null);
                bool okX, okY, okZ;
                float px = BridgeHelpers.ReadFloatMember(pos, "X", out okX);
                float py = BridgeHelpers.ReadFloatMember(pos, "Y", out okY);
                float pz = BridgeHelpers.ReadFloatMember(pos, "Z", out okZ);
                if (!okX || !okY || !okZ || !BridgeHelpers.IsFinite(px) || !BridgeHelpers.IsFinite(py) || !BridgeHelpers.IsFinite(pz)) continue;

                float u, v;
                if (!MapJointToUV(pos, out u, out v)) continue;

                string jointAddr = string.Format(CultureInfo.InvariantCulture, "/lumap/bridge/body/{0}/joint/{1}", bodySlot, jointIdx);
                wire.SendOscFloats(jointAddr, u, v, pz, conf);
                curJoints.Add(jointAddr);

                if (jointIdx == JointHead && !hasViewer)
                {
                    wire.SendOscFloats("/lumap/bridge/viewer/0", px, py, pz, 0.0f, 0.0f, 1.0f);
                    hasViewer = true;
                }

                if (jointIdx == JointHandLeft || jointIdx == JointHandRight)
                {
                    int handSlot = jointIdx == JointHandLeft ? 0 : 1;
                    bool wallPoke = pz > 0.0f && Math.Abs(pz - wallZ) <= Math.Max(_touchMaxM, 0.12f);
                    bool reachFwd = hasTorsoZ && (torsoZ - pz) > 0.30f;
                    float pinch = (wallPoke || reachFwd) ? 1.0f : 0.0f;
                    string handAddr = string.Format(CultureInfo.InvariantCulture, "/lumap/bridge/body/{0}/hand/{1}", bodySlot, handSlot);
                    wire.SendOscFloats(handAddr, u, v, pinch, pz, conf);
                    curHands.Add(handAddr);

                    float dist = Math.Abs(pz - wallZ);
                    if (pz > 0.0f && dist >= _touchMinM && dist <= _touchMaxM)
                    {
                        string touchAddr = string.Format(CultureInfo.InvariantCulture, "/lumap/bridge/touch/v1-hand-{0}-{1}", bodySlot, handSlot);
                        wire.SendOscFloats(touchAddr, u, v, dist, 1.0f);
                        curTouches[touchAddr] = new TouchRecord(touchAddr, u, v, dist);
                    }
                }
            }
        }

        private static string ExplainStatus(string status)
        {
            if (status == "DeviceNotSupported") return "Xbox 360 Kinect requires the full Kinect for Windows SDK v1.8 (KinectSDK-v1.8-Setup.exe), not the Runtime-only installer.";
            if (status == "NotPowered") return "Kinect v1 needs its external 12V power adapter plugged in.";
            if (status == "InsufficientBandwidth") return "Kinect v1 does not have enough USB 2.0 bandwidth. Try another USB port.";
            if (status == "DeviceNotGenuine") return "Kinect v1 reported a non-genuine device error.";
            if (status == "Initializing") return "Kinect v1 is still starting up.";
            if (status == "Error") return "Kinect v1 reported a hardware error.";
            if (status == "Disconnected") return "Kinect v1 is unplugged.";
            return "Kinect v1 status: " + status;
        }
    }
}
