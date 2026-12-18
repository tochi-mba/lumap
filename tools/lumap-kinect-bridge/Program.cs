using System.Diagnostics;

namespace LumapKinectBridge;

public interface IKinectBackend : IDisposable
{
    string Name { get; }
    bool TryOpen();
    void Run(WireProtocol wire, CancellationToken ct);
}

internal static class Program
{
    private static int Main(string[] args)
    {
        int parentPid = ParseInt(args, "--parent-pid", 0);
        int depthPort = ParseInt(args, "--depth-port", 9470);
        int oscPort = ParseInt(args, "--osc-port", 9471);
        float wallZ = ParseFloat(args, "--wall-z", 2.2f);
        float touchMin = ParseFloat(args, "--touch-min-m", 0.01f);
        float touchMax = ParseFloat(args, "--touch-max-m", 0.03f);

        using var cts = new CancellationTokenSource();
        Console.CancelKeyPress += (_, e) =>
        {
            e.Cancel = true;
            cts.Cancel();
        };

        using var watchdog = StartParentWatchdog(parentPid, cts);
        using var wire = new WireProtocol(depthPort, oscPort);

        IKinectBackend[] candidates =
        [
            new KinectV2Backend(wallZ, touchMin, touchMax),
            new KinectV1Backend(wallZ, touchMin, touchMax),
        ];

        using IKinectBackend? active = candidates.FirstOrDefault(b => b.TryOpen());
        if (active is null)
        {
            Console.Error.WriteLine("No Kinect v1 (SDK 1.8) or Kinect v2 (SDK 2.0) sensor detected.");
            return 2;
        }

        Console.Error.WriteLine($"lumap-kinect-bridge active: {active.Name} -> TCP {depthPort}, UDP {oscPort}");
        active.Run(wire, cts.Token);
        return 0;
    }

    private static Timer? StartParentWatchdog(int parentPid, CancellationTokenSource cts)
    {
        if (parentPid <= 0)
        {
            return null;
        }

        return new Timer(_ =>
        {
            try
            {
                using var proc = Process.GetProcessById(parentPid);
                if (proc.HasExited)
                {
                    cts.Cancel();
                }
            }
            catch
            {
                cts.Cancel();
            }
        }, null, dueTime: 250, period: 250);
    }

    private static int ParseInt(string[] args, string flag, int fallback)
    {
        int idx = Array.IndexOf(args, flag);
        return idx >= 0 && idx + 1 < args.Length && int.TryParse(args[idx + 1], out int v)
            ? v
            : fallback;
    }

    private static float ParseFloat(string[] args, string flag, float fallback)
    {
        int idx = Array.IndexOf(args, flag);
        return idx >= 0 && idx + 1 < args.Length && float.TryParse(args[idx + 1], out float v)
            ? v
            : fallback;
    }
}
