using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;

namespace LumapKinectBridge;

public enum SensorKind : byte
{
    Generic = 0,
    KinectV1 = 1,
    KinectV2 = 2,
}

/// <summary>
/// Shared LMDP v1 binary depth/silhouette encoder and localhost OSC UDP sender
/// matching <c>crates/lumap-vision/src/depth_input.rs</c>.
/// </summary>
public sealed class WireProtocol : IDisposable
{
    public const ushort ProtocolVersion = 1;
    public const int HeaderBytes = 32;
    public const byte FlagSilhouette = 1 << 0;
    public const byte FlagDepthMm = 1 << 1;

    private readonly IPEndPoint _tcpEndpoint;
    private readonly IPEndPoint _udpEndpoint;
    private readonly UdpClient _udp = new();
    private TcpClient? _tcp;
    private NetworkStream? _stream;

    public WireProtocol(int tcpPort, int udpPort)
    {
        _tcpEndpoint = new IPEndPoint(IPAddress.Loopback, tcpPort);
        _udpEndpoint = new IPEndPoint(IPAddress.Loopback, udpPort);
    }

    public void SendDepthFrame(
        SensorKind sensor,
        uint width,
        uint height,
        ulong timestampMs,
        ReadOnlySpan<byte> silhouette,
        ReadOnlySpan<ushort> depthMm = default)
    {
        int px = checked((int)(width * height));
        if (silhouette.Length != px)
        {
            throw new ArgumentException("Silhouette length must equal width * height.");
        }

        bool hasDepth = !depthMm.IsEmpty;
        if (hasDepth && depthMm.Length != px)
        {
            throw new ArgumentException("Depth buffer length must equal width * height.");
        }

        int depthBytes = hasDepth ? px * 2 : 0;
        int frameLen = HeaderBytes + px + depthBytes;
        byte[] packet = new byte[4 + frameLen];
        BinaryPrimitives.WriteUInt32LittleEndian(packet.AsSpan(0, 4), (uint)frameLen);

        Span<byte> header = packet.AsSpan(4, HeaderBytes);
        "LMDP"u8.CopyTo(header[..4]);
        BinaryPrimitives.WriteUInt16LittleEndian(header[4..6], ProtocolVersion);
        header[6] = (byte)sensor;
        header[7] = (byte)(FlagSilhouette | (hasDepth ? FlagDepthMm : 0));
        BinaryPrimitives.WriteUInt32LittleEndian(header[8..12], width);
        BinaryPrimitives.WriteUInt32LittleEndian(header[12..16], height);
        BinaryPrimitives.WriteUInt64LittleEndian(header[16..24], timestampMs);
        BinaryPrimitives.WriteUInt32LittleEndian(header[24..28], (uint)px);
        BinaryPrimitives.WriteUInt32LittleEndian(header[28..32], (uint)depthBytes);

        silhouette.CopyTo(packet.AsSpan(4 + HeaderBytes, px));
        if (hasDepth)
        {
            Span<byte> dst = packet.AsSpan(4 + HeaderBytes + px, depthBytes);
            for (int i = 0; i < px; i++)
            {
                BinaryPrimitives.WriteUInt16LittleEndian(dst.Slice(i * 2, 2), depthMm[i]);
            }
        }

        try
        {
            EnsureTcp();
            _stream?.Write(packet, 0, packet.Length);
        }
        catch
        {
            ResetTcp();
        }
    }

    public void SendOscFloats(string address, params float[] args)
    {
        byte[] addrBytes = PadOscString(address);
        byte[] tagBytes = PadOscString("," + new string('f', args.Length));
        byte[] msg = new byte[addrBytes.Length + tagBytes.Length + args.Length * 4];
        addrBytes.CopyTo(msg, 0);
        tagBytes.CopyTo(msg, addrBytes.Length);
        int offset = addrBytes.Length + tagBytes.Length;
        foreach (float v in args)
        {
            BinaryPrimitives.WriteSingleBigEndian(msg.AsSpan(offset, 4), v);
            offset += 4;
        }
        _udp.Send(msg, msg.Length, _udpEndpoint);
    }

    private void EnsureTcp()
    {
        if (_tcp is { Connected: true } && _stream is not null)
        {
            return;
        }
        _tcp = new TcpClient { NoDelay = true };
        _tcp.Connect(_tcpEndpoint);
        _stream = _tcp.GetStream();
    }

    private void ResetTcp()
    {
        _stream?.Dispose();
        _tcp?.Dispose();
        _stream = null;
        _tcp = null;
    }

    private static byte[] PadOscString(string text)
    {
        byte[] utf8 = Encoding.UTF8.GetBytes(text);
        int padded = ((utf8.Length + 1) + 3) & ~3;
        byte[] buf = new byte[padded];
        utf8.CopyTo(buf, 0);
        return buf;
    }

    public void Dispose()
    {
        ResetTcp();
        _udp.Dispose();
    }
}
