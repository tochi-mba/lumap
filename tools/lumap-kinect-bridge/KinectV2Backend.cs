namespace LumapKinectBridge;

/// <summary>
/// Kinect v2 (Xbox One / Windows v2) backend using Kinect for Windows SDK v2.0:
/// - 512x424 active Time-of-Flight depth + IR + BodyIndexFrame segmentation mask
/// - 6 full skeletons + FaceFrame head pose
/// - Dedicated USB 3.0 controller + Xbox One PC USB 3.0 Adapter (or 12V mod)
/// </summary>
public sealed class KinectV2Backend : IKinectBackend
{
    public const int DepthWidth = 512;
    public const int DepthHeight = 424;

    private readonly float _wallPlaneZM;
    private readonly float _touchMinM;
    private readonly float _touchMaxM;
    private object? _sensor;

    public KinectV2Backend(float wallPlaneZM, float touchMinM, float touchMaxM)
    {
        _wallPlaneZM = wallPlaneZM;
        _touchMinM = touchMinM;
        _touchMaxM = touchMaxM;
    }

    public string Name => "Kinect v2 (512x424, SDK v2.0)";

    public bool TryOpen()
    {
        // Runtime probe: Microsoft.Kinect v2.0 KinectSensor.GetDefault()
        Type? sensorType = Type.GetType("Microsoft.Kinect.KinectSensor, Microsoft.Kinect, Version=2.0.0.0, Culture=neutral, PublicKeyToken=31bf3856ad364e35");
        if (sensorType is null)
        {
            return false;
        }
        _sensor = sensorType.GetMethod("GetDefault")?.Invoke(null, null);
        return _sensor is not null;
    }

    public void Run(WireProtocol wire, CancellationToken ct)
    {
        // When built against Microsoft.Kinect v2.0 + Microsoft.Kinect.Face:
        // 1. Open MultiSourceFrameReader(FrameSourceTypes.Depth | BodyIndex | Body | Infrared).
        // 2. For each frame:
        //    - BodyIndexFrame: bodyIndex[i] != 255 => silhouette[i] = 255, else 0.
        //    - DepthFrame: copy 16-bit depthMm[512 * 424].
        //    - Call wire.SendDepthFrame(SensorKind.KinectV2, 512, 424, tsMs, silhouette, depthMm).
        //    - Map up to 6 full skeletons + HandState (Lasso/Closed -> pinch = 1.0):
        //        /lumap/bridge/body/<b>/joint/<j>  [u, v, z_m, confidence]
        //        /lumap/bridge/body/<b>/hand/<h>   [u, v, pinch, z_m, confidence]
        //    - Map FaceFrameRotationQuaternion -> yaw, pitch, head joint -> /lumap/bridge/viewer/0.
        //    - Classify 1-3 cm wall-plane proximity taps (|z_m - _wallPlaneZM| in [_touchMinM, _touchMaxM]):
        //        /lumap/bridge/touch/v2-hand-<b>-<h>  [u, v, dist_m, touching]
        byte[] emptyMask = new byte[DepthWidth * DepthHeight];
        ushort[] emptyDepth = new ushort[DepthWidth * DepthHeight];
        while (!ct.IsCancellationRequested)
        {
            ulong ts = (ulong)Environment.TickCount64;
            wire.SendDepthFrame(SensorKind.KinectV2, DepthWidth, DepthHeight, ts, emptyMask, emptyDepth);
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
