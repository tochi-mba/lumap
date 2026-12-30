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
    /// Kinect v2 (Xbox One / Windows v2) backend using reflection against
    /// Kinect for Windows SDK v2.0 (<c>Microsoft.Kinect.dll</c> v2.0.0.0).
    /// </summary>
    public sealed class KinectV2Backend : IKinectBackend
    {
        public const int DepthWidth = 512;
        public const int DepthHeight = 424;
        private const int ColorSrcWidth = 1920;
        private const int ColorSrcHeight = 1080;
        public const int ColorWidth = 960;
        public const int ColorHeight = 540;
        private const long ColorSendIntervalMs = 50;
        private const int MaxBodies = 6;
        private const int MaxJoints = 25;
        private const int JointHead = 3;
        private const int JointHandLeft = 7;
        private const int JointHandRight = 11;
        private const int AvailabilityTimeoutMs = 2500;
        private const int MaxConsecutiveReadErrors = 30;
        private const long HealthCheckIntervalMs = 250;

        private const string AssemblyStrongName =
            "Microsoft.Kinect, Version=2.0.0.0, Culture=neutral, PublicKeyToken=31bf3856ad364e35";

        private readonly object _controlLock = new object();
        private readonly float _touchMinM;
        private readonly float _touchMaxM;
        private readonly DepthForeground _depthForeground = new DepthForeground();
        private float _wallPlaneZM;

        private Assembly _sdkAssembly;
        private object _sensor;
        private object _depthReader;
        private object _bodyIndexReader;
        private object _bodyReader;
        private object _colorReader;
        private object _colorFormatRgba;
        private object _coordinateMapper;
        private Type _bodyType;
        private int _bodyCount;

        private MethodInfo _depthAcquire;
        private MethodInfo _depthCopyToArray;
        private MethodInfo _bodyIndexAcquire;
        private MethodInfo _bodyIndexCopyToArray;
        private MethodInfo _bodyAcquire;
        private MethodInfo _bodyGetAndRefresh;
        private MethodInfo _colorAcquire;
        private MethodInfo _colorCopyConverted;
        private MethodInfo _mapCameraToDepth;
        private MethodInfo _mapCameraToColor;

        private PropertyInfo _isAvailableProp;
        private PropertyInfo _bodyIsTrackedProp;
        private PropertyInfo _bodyJointsProp;
        private PropertyInfo _handLeftStateProp;
        private PropertyInfo _handRightStateProp;
        private PropertyInfo _kvpValueProp;
        private PropertyInfo _jointTypeProp;
        private PropertyInfo _jointTrackingStateProp;
        private PropertyInfo _jointPositionProp;

        public string Diagnostic { get; private set; }
        public bool RuntimeFound { get; private set; }

        public string Name
        {
            get { return "Kinect v2 (512x424, SDK v2.0)"; }
        }

        public KinectV2Backend(float wallPlaneZM, float touchMinM, float touchMaxM)
        {
            _wallPlaneZM = wallPlaneZM;
            _touchMinM = touchMinM;
            _touchMaxM = touchMaxM;
            Diagnostic = "Not probed yet.";
        }

        public void SetWallZ(float meters)
        {
            if (!BridgeHelpers.IsFinite(meters) || meters <= 0.1f || meters >= 20.0f)
            {
                return;
            }
            lock (_controlLock)
            {
                _wallPlaneZM = meters;
            }
        }

        public void SetTilt(int degrees)
        {
            // Kinect v2 has no motorized tilt base; safe no-op.
        }

        public bool TryOpen()
        {
            string programFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            string programFilesX86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
            string[] fallbackPaths = new string[]
            {
                @"C:\Windows\Microsoft.NET\assembly\GAC_MSIL\Microsoft.Kinect\v4.0_2.0.0.0__31bf3856ad364e35\Microsoft.Kinect.dll",
                string.IsNullOrEmpty(programFiles)
                    ? string.Empty
                    : Path.Combine(programFiles, "Microsoft SDKs", "Kinect", "v2.0_1409", "Assemblies", "Microsoft.Kinect.dll"),
                string.IsNullOrEmpty(programFilesX86)
                    ? string.Empty
                    : Path.Combine(programFilesX86, "Microsoft SDKs", "Kinect", "v2.0_1409", "Assemblies", "Microsoft.Kinect.dll"),
            };

            _sdkAssembly = BridgeHelpers.TryLoadKinectAssembly(AssemblyStrongName, fallbackPaths);
            if (_sdkAssembly == null)
            {
                RuntimeFound = false;
                Diagnostic = "Kinect for Windows SDK v2.0 runtime (Microsoft.Kinect 2.0) is not installed.";
                return false;
            }

            Type sensorType = _sdkAssembly.GetType("Microsoft.Kinect.KinectSensor", false);
            if (sensorType == null)
            {
                RuntimeFound = false;
                Diagnostic = "Microsoft.Kinect 2.0 assembly is missing KinectSensor.";
                return false;
            }

            RuntimeFound = true;
            MethodInfo getDefault = sensorType.GetMethod("GetDefault", BindingFlags.Public | BindingFlags.Static);
            if (getDefault == null)
            {
                Diagnostic = "Kinect v2 KinectSensor.GetDefault() was not found.";
                return false;
            }

            object sensor = null;
            try
            {
                sensor = getDefault.Invoke(null, null);
                if (sensor == null)
                {
                    Diagnostic = "Kinect SDK v2.0 is installed, but no default Kinect v2 sensor was returned.";
                    return false;
                }

                MethodInfo openMethod = sensorType.GetMethod("Open", Type.EmptyTypes);
                PropertyInfo isAvailableProp = sensorType.GetProperty("IsAvailable");
                openMethod.Invoke(sensor, null);

                Stopwatch wait = Stopwatch.StartNew();
                bool available = false;
                while (wait.ElapsedMilliseconds < AvailabilityTimeoutMs)
                {
                    object availObj = isAvailableProp != null ? isAvailableProp.GetValue(sensor, null) : null;
                    if (availObj is bool && (bool)availObj)
                    {
                        available = true;
                        break;
                    }
                    Thread.Sleep(50);
                }

                if (!available)
                {
                    SafeCloseSensor(sensor);
                    Diagnostic = "Kinect v2 did not become available within 2.5 s. Check the USB 3.0 Adapter and 12V power.";
                    return false;
                }

                _sensor = sensor;
                _isAvailableProp = isAvailableProp;
                Diagnostic = "Kinect v2 sensor connected (512x424).";
                return true;
            }
            catch (Exception ex)
            {
                SafeCloseSensor(sensor);
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Diagnostic = "Failed to open Kinect v2 sensor: " + inner.Message;
                return false;
            }
        }

        public bool Run(WireProtocol wire, CancellationToken ct)
        {
            if (_sensor == null || _sdkAssembly == null)
            {
                return false;
            }
            if (!OpenReaders())
            {
                return false;
            }

            int px = DepthWidth * DepthHeight;
            ushort[] depthMm = new ushort[px];
            byte[] bodyIndexRaw = new byte[px];
            byte[] playerMask = new byte[px];
            byte[] silhouette = new byte[px];
            byte[] fullRgba = _colorReader != null ? new byte[ColorSrcWidth * ColorSrcHeight * 4] : null;
            byte[] halfRgba = _colorReader != null ? new byte[ColorWidth * ColorHeight * 4] : null;
            Array bodies = Array.CreateInstance(_bodyType, _bodyCount);
            bool hasDepthFrame = false;

            HashSet<string> prevJoints = new HashSet<string>();
            HashSet<string> prevHands = new HashSet<string>();
            Dictionary<string, TouchRecord> prevTouches = new Dictionary<string, TouchRecord>();
            bool hadViewer = false;

            Stopwatch clock = Stopwatch.StartNew();
            long lastPingMs = -500;
            long lastHealthMs = 0;
            long lastColorSentMs = -ColorSendIntervalMs;
            int consecutiveErrors = 0;

            while (!ct.IsCancellationRequested)
            {
                long nowMs = clock.ElapsedMilliseconds;
                if (nowMs - lastHealthMs >= HealthCheckIntervalMs || consecutiveErrors > 0)
                {
                    lastHealthMs = nowMs;
                    if (!IsSensorAvailable())
                    {
                        Console.Error.WriteLine("Kinect v2 sensor is no longer available.");
                        return false;
                    }
                }

                bool didWork = false;
                bool biError;
                if (ProcessBodyIndexFrame(bodyIndexRaw, playerMask, out biError))
                {
                    didWork = true;
                    consecutiveErrors = 0;
                }
                else if (biError)
                {
                    consecutiveErrors++;
                    if (consecutiveErrors >= MaxConsecutiveReadErrors)
                    {
                        Console.Error.WriteLine(string.Format(
                            CultureInfo.InvariantCulture,
                            "Kinect v2 stopped after {0} consecutive read errors.",
                            consecutiveErrors));
                        return false;
                    }
                }

                bool depthError;
                if (ProcessDepthFrame(wire, clock, depthMm, playerMask, silhouette, out depthError))
                {
                    didWork = true;
                    hasDepthFrame = true;
                    consecutiveErrors = 0;
                }
                else if (depthError)
                {
                    consecutiveErrors++;
                    if (consecutiveErrors >= MaxConsecutiveReadErrors)
                    {
                        Console.Error.WriteLine(string.Format(
                            CultureInfo.InvariantCulture,
                            "Kinect v2 stopped after {0} consecutive read errors.",
                            consecutiveErrors));
                        return false;
                    }
                }

                if (ProcessColorFrame(wire, clock, fullRgba, halfRgba, ref lastColorSentMs))
                {
                    didWork = true;
                }

                bool bodyError;
                if (ProcessBodyFrame(
                    wire,
                    bodies,
                    depthMm,
                    silhouette,
                    hasDepthFrame,
                    ref prevJoints,
                    ref prevHands,
                    ref prevTouches,
                    ref hadViewer,
                    out bodyError))
                {
                    didWork = true;
                    consecutiveErrors = 0;
                }
                else if (bodyError)
                {
                    consecutiveErrors++;
                    if (consecutiveErrors >= MaxConsecutiveReadErrors)
                    {
                        Console.Error.WriteLine(string.Format(
                            CultureInfo.InvariantCulture,
                            "Kinect v2 stopped after {0} consecutive read errors.",
                            consecutiveErrors));
                        return false;
                    }
                }

                nowMs = clock.ElapsedMilliseconds;
                if (nowMs - lastPingMs >= 500)
                {
                    wire.SendOscFloats("/lumap/bridge/ping", 1.0f);
                    lastPingMs = nowMs;
                }

                if (!didWork)
                {
                    Thread.Sleep(10);
                }
            }

            return true;
        }

        private bool IsSensorAvailable()
        {
            if (_sensor == null || _isAvailableProp == null)
            {
                return false;
            }
            try
            {
                object availObj = _isAvailableProp.GetValue(_sensor, null);
                return availObj is bool && (bool)availObj;
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v2 availability check failed: " + inner.Message);
                return false;
            }
        }

        public void Dispose()
        {
            SafeDispose(_colorReader);
            SafeDispose(_bodyReader);
            SafeDispose(_bodyIndexReader);
            SafeDispose(_depthReader);
            _colorReader = null;
            _colorAcquire = null;
            _colorCopyConverted = null;
            _mapCameraToColor = null;
            _bodyReader = null;
            _bodyIndexReader = null;
            _depthReader = null;

            SafeCloseSensor(_sensor);
            _sensor = null;
            _coordinateMapper = null;
        }

        private bool OpenReaders()
        {
            try
            {
                Type sensorType = _sensor.GetType();
                object depthSource = sensorType.GetProperty("DepthFrameSource").GetValue(_sensor, null);
                object bodyIndexSource = sensorType.GetProperty("BodyIndexFrameSource").GetValue(_sensor, null);
                object bodySource = sensorType.GetProperty("BodyFrameSource").GetValue(_sensor, null);
                _coordinateMapper = sensorType.GetProperty("CoordinateMapper").GetValue(_sensor, null);

                _depthReader = depthSource.GetType().GetMethod("OpenReader", Type.EmptyTypes).Invoke(depthSource, null);
                _bodyIndexReader = bodyIndexSource.GetType().GetMethod("OpenReader", Type.EmptyTypes).Invoke(bodyIndexSource, null);
                _bodyReader = bodySource.GetType().GetMethod("OpenReader", Type.EmptyTypes).Invoke(bodySource, null);

                _depthAcquire = _depthReader.GetType().GetMethod("AcquireLatestFrame", Type.EmptyTypes);
                _bodyIndexAcquire = _bodyIndexReader.GetType().GetMethod("AcquireLatestFrame", Type.EmptyTypes);
                _bodyAcquire = _bodyReader.GetType().GetMethod("AcquireLatestFrame", Type.EmptyTypes);

                PropertyInfo bodyCountProp = bodySource.GetType().GetProperty("BodyCount");
                _bodyCount = bodyCountProp != null ? Convert.ToInt32(bodyCountProp.GetValue(bodySource, null), CultureInfo.InvariantCulture) : MaxBodies;
                if (_bodyCount <= 0)
                {
                    _bodyCount = MaxBodies;
                }

                _bodyType = _sdkAssembly.GetType("Microsoft.Kinect.Body", true);
                _bodyIsTrackedProp = _bodyType.GetProperty("IsTracked");
                _bodyJointsProp = _bodyType.GetProperty("Joints");
                _handLeftStateProp = _bodyType.GetProperty("HandLeftState");
                _handRightStateProp = _bodyType.GetProperty("HandRightState");

                Type jointType = _sdkAssembly.GetType("Microsoft.Kinect.Joint", true);
                _jointTypeProp = jointType.GetProperty("JointType");
                _jointTrackingStateProp = jointType.GetProperty("TrackingState");
                _jointPositionProp = jointType.GetProperty("Position");

                Type camPointType = _sdkAssembly.GetType("Microsoft.Kinect.CameraSpacePoint", true);
                _mapCameraToDepth = _coordinateMapper.GetType().GetMethod(
                    "MapCameraPointToDepthSpace",
                    new Type[] { camPointType });
                _mapCameraToColor = _coordinateMapper.GetType().GetMethod(
                    "MapCameraPointToColorSpace",
                    new Type[] { camPointType });

                try
                {
                    PropertyInfo colorSrcProp = sensorType.GetProperty("ColorFrameSource");
                    Type colorFormatType = _sdkAssembly.GetType("Microsoft.Kinect.ColorImageFormat", false);
                    if (colorSrcProp != null && colorFormatType != null)
                    {
                        object colorSource = colorSrcProp.GetValue(_sensor, null);
                        if (colorSource != null)
                        {
                            _colorReader = colorSource.GetType().GetMethod("OpenReader", Type.EmptyTypes).Invoke(colorSource, null);
                            _colorAcquire = _colorReader.GetType().GetMethod("AcquireLatestFrame", Type.EmptyTypes);
                            _colorFormatRgba = Enum.Parse(colorFormatType, "Rgba");
                        }
                    }
                }
                catch (Exception ex)
                {
                    Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                    Console.Error.WriteLine("Kinect v2 color reader unavailable (depth still active): " + inner.Message);
                    SafeDispose(_colorReader);
                    _colorReader = null;
                    _colorAcquire = null;
                }

                return true;
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Diagnostic = "Failed to open Kinect v2 readers: " + inner.Message;
                Console.Error.WriteLine(Diagnostic);
                return false;
            }
        }

        private bool ProcessBodyIndexFrame(byte[] bodyIndexRaw, byte[] playerMask, out bool hadError)
        {
            hadError = false;
            object frame = null;
            try
            {
                frame = _bodyIndexAcquire.Invoke(_bodyIndexReader, null);
                if (frame == null)
                {
                    return false;
                }
                if (_bodyIndexCopyToArray == null)
                {
                    _bodyIndexCopyToArray = frame.GetType().GetMethod("CopyFrameDataToArray", new Type[] { typeof(byte[]) });
                }
                _bodyIndexCopyToArray.Invoke(frame, new object[] { bodyIndexRaw });
                int px = bodyIndexRaw.Length;
                for (int i = 0; i < px; i++)
                {
                    playerMask[i] = bodyIndexRaw[i] != 255 ? (byte)255 : (byte)0;
                }
                return true;
            }
            catch (Exception ex)
            {
                hadError = true;
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v2 body-index frame error: " + inner.Message);
                return false;
            }
            finally
            {
                SafeDispose(frame);
            }
        }

        private bool ProcessDepthFrame(WireProtocol wire, Stopwatch clock, ushort[] depthMm, byte[] playerMask, byte[] silhouette, out bool hadError)
        {
            hadError = false;
            object frame = null;
            try
            {
                frame = _depthAcquire.Invoke(_depthReader, null);
                if (frame == null)
                {
                    return false;
                }
                if (_depthCopyToArray == null)
                {
                    _depthCopyToArray = frame.GetType().GetMethod("CopyFrameDataToArray", new Type[] { typeof(ushort[]) });
                }
                _depthCopyToArray.Invoke(frame, new object[] { depthMm });
                float wallZ;
                lock (_controlLock)
                {
                    wallZ = _wallPlaneZM;
                }
                _depthForeground.BuildForegroundMask(depthMm, playerMask, silhouette, DepthWidth, DepthHeight, wallZ);
                ulong tsMs = (ulong)clock.ElapsedMilliseconds;
                wire.SendDepthFrame(SensorKind.KinectV2, DepthWidth, DepthHeight, tsMs, silhouette, depthMm);
                return true;
            }
            catch (Exception ex)
            {
                hadError = true;
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v2 depth frame error: " + inner.Message);
                return false;
            }
            finally
            {
                SafeDispose(frame);
            }
        }

        private bool ProcessColorFrame(
            WireProtocol wire,
            Stopwatch clock,
            byte[] fullRgba,
            byte[] halfRgba,
            ref long lastColorSentMs)
        {
            if (_colorReader == null || _colorAcquire == null || fullRgba == null || halfRgba == null)
            {
                return false;
            }
            object frame = null;
            try
            {
                frame = _colorAcquire.Invoke(_colorReader, null);
                if (frame == null)
                {
                    return false;
                }
                long nowMs = clock.ElapsedMilliseconds;
                if (nowMs - lastColorSentMs < ColorSendIntervalMs)
                {
                    return true;
                }
                if (_colorCopyConverted == null)
                {
                    Type colorFormatType = _sdkAssembly.GetType("Microsoft.Kinect.ColorImageFormat", false);
                    if (colorFormatType != null)
                    {
                        _colorCopyConverted = frame.GetType().GetMethod(
                            "CopyConvertedFrameDataToArray",
                            new Type[] { typeof(byte[]), colorFormatType });
                    }
                }
                if (_colorCopyConverted == null)
                {
                    return false;
                }
                _colorCopyConverted.Invoke(frame, new object[] { fullRgba, _colorFormatRgba });
                Downscale2x2(fullRgba, halfRgba);
                wire.SendColorFrame(SensorKind.KinectV2, ColorWidth, ColorHeight, (ulong)nowMs, halfRgba);
                lastColorSentMs = nowMs;
                return true;
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v2 color frame error: " + inner.Message);
                return false;
            }
            finally
            {
                SafeDispose(frame);
            }
        }

        private static void Downscale2x2(byte[] src, byte[] dst)
        {
            int srcStride = ColorSrcWidth * 4;
            int di = 0;
            for (int y = 0; y < ColorHeight; y++)
            {
                int row0 = (y * 2) * srcStride;
                int row1 = row0 + srcStride;
                for (int x = 0; x < ColorWidth; x++)
                {
                    int col = x * 8;
                    int a = row0 + col;
                    int b = a + 4;
                    int c = row1 + col;
                    int d = c + 4;
                    dst[di] = (byte)((src[a] + src[b] + src[c] + src[d]) >> 2);
                    dst[di + 1] = (byte)((src[a + 1] + src[b + 1] + src[c + 1] + src[d + 1]) >> 2);
                    dst[di + 2] = (byte)((src[a + 2] + src[b + 2] + src[c + 2] + src[d + 2]) >> 2);
                    dst[di + 3] = 255;
                    di += 4;
                }
            }
        }

        private bool ProcessBodyFrame(
            WireProtocol wire,
            Array bodies,
            ushort[] depthMm,
            byte[] silhouette,
            bool hasDepthFrame,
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
                frame = _bodyAcquire.Invoke(_bodyReader, null);
                if (frame == null)
                {
                    return false;
                }
                if (_bodyGetAndRefresh == null)
                {
                    Type listType = typeof(IList<>).MakeGenericType(_bodyType);
                    _bodyGetAndRefresh = frame.GetType().GetMethod("GetAndRefreshBodyData", new Type[] { listType });
                }
                _bodyGetAndRefresh.Invoke(frame, new object[] { bodies });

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

                for (int i = 0; i < bodies.Length && bodySlot < MaxBodies; i++)
                {
                    object body = bodies.GetValue(i);
                    if (body == null)
                    {
                        continue;
                    }
                    object trackedObj = _bodyIsTrackedProp.GetValue(body, null);
                    if (!(trackedObj is bool) || !(bool)trackedObj)
                    {
                        continue;
                    }
                    EmitBody(wire, body, bodySlot, wallZ, curJoints, curHands, curTouches, ref hasViewer);
                    bodySlot++;
                }

                if (bodySlot == 0 && hasDepthFrame)
                {
                    float bu, bv, bzM;
                    bool bPinch;
                    if (_depthForeground.FindClosestHandBlob(depthMm, silhouette, DepthWidth, DepthHeight, wallZ, out bu, out bv, out bzM, out bPinch))
                    {
                        string blobHandAddr = "/lumap/bridge/body/0/hand/0";
                        wire.SendOscFloats(blobHandAddr, bu, bv, bPinch ? 1.0f : 0.0f, bzM, 0.7f);
                        curHands.Add(blobHandAddr);

                        float blobDist = Math.Abs(bzM - wallZ);
                        if (bzM > 0.0f && blobDist <= Math.Max(_touchMaxM, 0.14f))
                        {
                            string blobTouchAddr = "/lumap/bridge/touch/v2-blob-0";
                            wire.SendOscFloats(blobTouchAddr, bu, bv, blobDist, 1.0f);
                            curTouches[blobTouchAddr] = new TouchRecord(blobTouchAddr, bu, bv, blobDist);
                        }
                    }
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
                Console.Error.WriteLine("Kinect v2 body frame error: " + inner.Message);
                return false;
            }
            finally
            {
                SafeDispose(frame);
            }
        }

        private bool MapCameraToUV(object pos, out float u, out float v)
        {
            u = 0.0f;
            v = 0.0f;
            if (_colorReader != null && _mapCameraToColor != null)
            {
                try
                {
                    object colorPt = _mapCameraToColor.Invoke(_coordinateMapper, new object[] { pos });
                    bool okCx, okCy;
                    float cx = BridgeHelpers.ReadFloatMember(colorPt, "X", out okCx);
                    float cy = BridgeHelpers.ReadFloatMember(colorPt, "Y", out okCy);
                    if (okCx && okCy && BridgeHelpers.IsFinite(cx) && BridgeHelpers.IsFinite(cy))
                    {
                        u = BridgeHelpers.Clamp01(cx / ColorSrcWidth);
                        v = BridgeHelpers.Clamp01(cy / ColorSrcHeight);
                        return true;
                    }
                }
                catch (Exception ex)
                {
                    Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                    Console.Error.WriteLine("Kinect v2 MapCameraPointToColorSpace failed: " + inner.Message);
                }
            }

            object depthPt = _mapCameraToDepth.Invoke(_coordinateMapper, new object[] { pos });
            bool okDx, okDy;
            float dx = BridgeHelpers.ReadFloatMember(depthPt, "X", out okDx);
            float dy = BridgeHelpers.ReadFloatMember(depthPt, "Y", out okDy);
            if (!okDx || !okDy || !BridgeHelpers.IsFinite(dx) || !BridgeHelpers.IsFinite(dy))
            {
                return false;
            }
            u = BridgeHelpers.Clamp01(dx / DepthWidth);
            v = BridgeHelpers.Clamp01(dy / DepthHeight);
            return true;
        }

        private void EmitBody(
            WireProtocol wire,
            object body,
            int bodySlot,
            float wallZ,
            HashSet<string> curJoints,
            HashSet<string> curHands,
            Dictionary<string, TouchRecord> curTouches,
            ref bool hasViewer)
        {
            IEnumerable joints = _bodyJointsProp.GetValue(body, null) as IEnumerable;
            if (joints == null)
            {
                return;
            }

            bool leftPinch = IsPinchState(_handLeftStateProp.GetValue(body, null));
            bool rightPinch = IsPinchState(_handRightStateProp.GetValue(body, null));

            foreach (object entry in joints)
            {
                if (entry == null)
                {
                    continue;
                }
                if (_kvpValueProp == null)
                {
                    _kvpValueProp = entry.GetType().GetProperty("Value");
                }
                object joint = _kvpValueProp != null ? _kvpValueProp.GetValue(entry, null) : entry;
                if (joint == null)
                {
                    continue;
                }

                object trackStateObj = _jointTrackingStateProp.GetValue(joint, null);
                if (trackStateObj == null)
                {
                    continue;
                }
                string trackState = trackStateObj.ToString();
                if (trackState == "NotTracked")
                {
                    continue;
                }
                float conf = trackState == "Tracked" ? 1.0f : 0.5f;
                int jointIdx = Convert.ToInt32(_jointTypeProp.GetValue(joint, null), CultureInfo.InvariantCulture);
                if (jointIdx < 0 || jointIdx >= MaxJoints)
                {
                    continue;
                }

                object pos = _jointPositionProp.GetValue(joint, null);
                bool okX, okY, okZ;
                float px = BridgeHelpers.ReadFloatMember(pos, "X", out okX);
                float py = BridgeHelpers.ReadFloatMember(pos, "Y", out okY);
                float pz = BridgeHelpers.ReadFloatMember(pos, "Z", out okZ);
                if (!okX || !okY || !okZ || !BridgeHelpers.IsFinite(px) || !BridgeHelpers.IsFinite(py) || !BridgeHelpers.IsFinite(pz))
                {
                    continue;
                }

                float u, v;
                if (!MapCameraToUV(pos, out u, out v))
                {
                    continue;
                }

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
                    float pinch = handSlot == 0 ? (leftPinch ? 1.0f : 0.0f) : (rightPinch ? 1.0f : 0.0f);
                    string handAddr = string.Format(CultureInfo.InvariantCulture, "/lumap/bridge/body/{0}/hand/{1}", bodySlot, handSlot);
                    wire.SendOscFloats(handAddr, u, v, pinch, pz, conf);
                    curHands.Add(handAddr);

                    float dist = Math.Abs(pz - wallZ);
                    if (pz > 0.0f && dist >= _touchMinM && dist <= _touchMaxM)
                    {
                        string touchAddr = string.Format(CultureInfo.InvariantCulture, "/lumap/bridge/touch/v2-hand-{0}-{1}", bodySlot, handSlot);
                        wire.SendOscFloats(touchAddr, u, v, dist, 1.0f);
                        curTouches[touchAddr] = new TouchRecord(touchAddr, u, v, dist);
                    }
                }
            }
        }

        private static bool IsPinchState(object stateObj)
        {
            if (stateObj == null)
            {
                return false;
            }
            string name = stateObj.ToString();
            return name == "Closed" || name == "Lasso";
        }

        private static void SafeDispose(object obj)
        {
            IDisposable disp = obj as IDisposable;
            if (disp != null)
            {
                try
                {
                    disp.Dispose();
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("Kinect v2 Dispose failed: " + ex.Message);
                }
            }
        }

        private static void SafeCloseSensor(object sensor)
        {
            if (sensor == null)
            {
                return;
            }
            try
            {
                MethodInfo closeMethod = sensor.GetType().GetMethod("Close", Type.EmptyTypes);
                if (closeMethod != null)
                {
                    closeMethod.Invoke(sensor, null);
                }
            }
            catch (Exception ex)
            {
                Exception inner = ex.InnerException != null ? ex.InnerException : ex;
                Console.Error.WriteLine("Kinect v2 Close failed: " + inner.Message);
            }
            SafeDispose(sensor);
        }
    }
}
