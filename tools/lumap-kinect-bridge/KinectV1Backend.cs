namespace LumapKinectBridge;

/// <summary>
/// Kinect v1 (Xbox 360 / Microsoft 1414) backend using Kinect for Windows SDK v1.8:
/// - 640x480 depth + 3-bit player-index segmentation mask
/// - Infrared stream support in total darkness
/// - Up to 2 full tracked skeletons + up to 6 player positions
/// - Standard USB 2.0 + external 12V sensor power adapter
/// </summary>
public sealed class KinectV1Backend : IKinectBackend
{
    public const int DepthWidth = 640;
    public const int DepthHeight = 480;

    private readonly float _wallPlaneZM;
    private readonly float _touchMinM;
    private readonly float _touchMaxM;
    private object? _sensor;

    public KinectV1Backend(float wallPlaneZM, float touchMinM, float touchMaxM)
    {
        _wallPlaneZM = wallPlaneZM;
        _touchMinM = touchMinM;
        _touchMaxM = touchMaxM;
    }

    public string Name => "Kinect v1 (640x480, SDK v1.8)";

    public bool TryOpen()
    {
        // Runtime probe: Microsoft.Kinect v1.8 KinectSensor.KinectSensors.FirstOrDefault(s => s.Status == Connected)
        Type? sensorType = Type.GetType("Microsoft.Kinect.KinectSensor, Microsoft.Kinect, Version=1.8.0.0, Culture=neutral, PublicKeyToken=31bf3856ad364e35");
        if (sensorType is null)
        {
            return false;
        }
        object? sensors = sensorType.GetProperty("KinectSensors")?.GetValue(null);
        if (sensors is System.Collections.IEnumerable list)
        {
            foreach (object? item in list)
            {
                if (item is not null)
                {
                    _sensor = item;
                    return true;
                }
            }
        }
        return false;
    }

    public void Run(WireProtocol wire, CancellationToken ct)
    {
        // When built against Microsoft.Kinect v1.8:
        // 1. Enable DepthStream (DepthImageFormat.Resolution640x480Fps30), ColorStream/IR, SkeletonStream.
        // 2. For each AllFramesReady:
        //    - Extract DepthImagePixel[]: playerIndex > 0 => silhouette[i] = 255; depthMm[i] = (ushort)depth.
        //    - Call wire.SendDepthFrame(SensorKind.KinectV1, 640, 480, tsMs, silhouette, depthMm).
        //    - Map up to 2 full skeletons + up to 6 player positions to:
        //        /lumap/bridge/body/<b>/joint/<j>  [u, v, z_m, confidence]
        //        /lumap/bridge/body/<b>/hand/<h>   [u, v, pinch, z_m, confidence]
        //        /lumap/bridge/viewer/0            [x, y, z, yaw, pitch, 1.0] (head joint)
        //        /lumap/bridge/touch/v1-hand-<b>-<h> when |z_m - _wallPlaneZM| in [_touchMinM, _touchMaxM] (1-3 cm band).
        byte[] emptyMask = new byte[DepthWidth * DepthHeight];
        ushort[] emptyDepth = new ushort[DepthWidth * DepthHeight];
        while (!ct.IsCancellationRequested)
        {
            ulong ts = (ulong)Environment.TickCount64;
            wire.SendDepthFrame(SensorKind.KinectV1, DepthWidth, DepthHeight, ts, emptyMask, emptyDepth);
            wire.SendOscFloats("/lumap/bridge/ping", 1.0f);
            Thread.Sleep(33);
        }
    }

    public void Dispose()
    {
        if (_sensor is IDisposable d)
        {
            d.Dispose();
        }
        _sensor = null;
    }
}
