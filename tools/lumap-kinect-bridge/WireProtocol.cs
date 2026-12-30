using System;
using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading;

namespace LumapKinectBridge
{
    public enum SensorKind : byte
    {
        Generic = 0,
        KinectV1 = 1,
        KinectV2 = 2,
        Lidar = 3,
        RealSense = 4,
    }

    /// <summary>
    /// Shared LMDP v1 binary depth/silhouette encoder and localhost OSC UDP sender
    /// matching <c>crates/lumap-vision/src/depth_input.rs</c>.
    /// </summary>
    public sealed class WireProtocol : IDisposable
    {
        public const ushort ProtocolVersion = 1;
        public const int HeaderBytes = 32;
        public const int ColorHeaderBytes = 24;
        public const byte FlagSilhouette = 1 << 0;
        public const byte FlagDepthMm = 1 << 1;
        public const uint MaxFrameWidth = 1920;
        public const uint MaxFrameHeight = 1080;
        public const int MaxPayloadBytes = 8 * 1024 * 1024;
        public const int MaxOscPacketBytes = 4096;
        private const int ReconnectCooldownMs = 500;
        private const int TcpSendBufferBytes = 4 * 1024 * 1024;
        private const int TxBufferShrinkThresholdBytes = 4 * 1024 * 1024;

        private static readonly byte[] Magic = new byte[] { (byte)'L', (byte)'M', (byte)'D', (byte)'P' };
        private static readonly byte[] ColorMagic = new byte[] { (byte)'L', (byte)'M', (byte)'C', (byte)'F' };

        private readonly object _tcpLock = new object();
        private readonly IPEndPoint _tcpEndpoint;
        private readonly IPEndPoint _udpEndpoint;
        private readonly UdpClient _udp;
        private readonly Stopwatch _reconnectClock;
        private bool _reconnectCooldownActive;
        private bool _tcpFailedLogged;
        private bool _udpFailedLogged;
        private TcpClient _tcp;
        private NetworkStream _stream;
        private byte[] _txBuffer;

        public WireProtocol(int tcpPort, int udpPort)
        {
            _tcpEndpoint = new IPEndPoint(IPAddress.Loopback, tcpPort);
            _udpEndpoint = new IPEndPoint(IPAddress.Loopback, udpPort);
            _udp = new UdpClient();
            _reconnectClock = new Stopwatch();
            _txBuffer = new byte[0];
        }

        public static byte[] EncodeDepthFrame(
            SensorKind sensor,
            uint width,
            uint height,
            ulong timestampMs,
            byte[] silhouette,
            ushort[] depthMm)
        {
            int frameLen = ValidateFrameArgs(width, height, silhouette, depthMm);
            byte[] frame = new byte[frameLen];
            WriteDepthFrameInto(frame, 0, sensor, width, height, timestampMs, silhouette, depthMm);
            return frame;
        }

        public static byte[] EncodeColorFrame(
            SensorKind sensor,
            uint width,
            uint height,
            ulong timestampMs,
            byte[] rgba)
        {
            int frameLen = ValidateColorArgs(width, height, rgba);
            byte[] frame = new byte[frameLen];
            WriteColorFrameInto(frame, 0, sensor, width, height, timestampMs, rgba);
            return frame;
        }

        public static byte[] FrameWithLengthPrefix(byte[] frame)
        {
            if (frame == null)
            {
                throw new ArgumentNullException("frame");
            }
            byte[] packet = new byte[4 + frame.Length];
            WriteUInt32LE(packet, 0, (uint)frame.Length);
            Buffer.BlockCopy(frame, 0, packet, 4, frame.Length);
            return packet;
        }

        public static byte[] EncodeOscFloats(string address, float[] args)
        {
            if (string.IsNullOrEmpty(address) || address[0] != '/')
            {
                throw new ArgumentException("OSC address must start with '/'.", "address");
            }
            int argCount = args == null ? 0 : args.Length;
            byte[] addrBytes = PadOscString(address);
            byte[] tagBytes = PadOscString("," + new string('f', argCount));
            int totalLen = addrBytes.Length + tagBytes.Length + (argCount * 4);
            if (totalLen > MaxOscPacketBytes)
            {
                throw new ArgumentException("OSC packet exceeds maximum allowed size.");
            }

            byte[] msg = new byte[totalLen];
            Buffer.BlockCopy(addrBytes, 0, msg, 0, addrBytes.Length);
            Buffer.BlockCopy(tagBytes, 0, msg, addrBytes.Length, tagBytes.Length);
            int offset = addrBytes.Length + tagBytes.Length;
            for (int i = 0; i < argCount; i++)
            {
                WriteSingleBE(msg, offset, args[i]);
                offset += 4;
            }
            return msg;
        }

        public void SendDepthFrame(
            SensorKind sensor,
            uint width,
            uint height,
            ulong timestampMs,
            byte[] silhouette,
            ushort[] depthMm)
        {
            int frameLen = ValidateFrameArgs(width, height, silhouette, depthMm);
            int packetLen = 4 + frameLen;
            lock (_tcpLock)
            {
                if (_txBuffer.Length < packetLen)
                {
                    _txBuffer = new byte[packetLen];
                }

                WriteUInt32LE(_txBuffer, 0, (uint)frameLen);
                WriteDepthFrameInto(_txBuffer, 4, sensor, width, height, timestampMs, silhouette, depthMm);
                SendTcpBufferLocked(packetLen, "Depth TCP send failed: ");
                ShrinkTxBufferLocked(packetLen);
            }
        }

        public void SendColorFrame(
            SensorKind sensor,
            uint width,
            uint height,
            ulong timestampMs,
            byte[] rgba)
        {
            int frameLen = ValidateColorArgs(width, height, rgba);
            int packetLen = 4 + frameLen;
            lock (_tcpLock)
            {
                if (_txBuffer.Length < packetLen)
                {
                    _txBuffer = new byte[packetLen];
                }

                WriteUInt32LE(_txBuffer, 0, (uint)frameLen);
                WriteColorFrameInto(_txBuffer, 4, sensor, width, height, timestampMs, rgba);
                SendTcpBufferLocked(packetLen, "Color TCP send failed: ");
                ShrinkTxBufferLocked(packetLen);
            }
        }

        private void ShrinkTxBufferLocked(int packetLen)
        {
            if (_txBuffer.Length > TxBufferShrinkThresholdBytes && packetLen <= (_txBuffer.Length / 2))
            {
                _txBuffer = new byte[packetLen];
            }
        }

        private void SendTcpBufferLocked(int packetLen, string errorPrefix)
        {
            try
            {
                EnsureTcp();
                if (_stream != null)
                {
                    _stream.Write(_txBuffer, 0, packetLen);
                }
            }
            catch (Exception ex)
            {
                if (!_tcpFailedLogged)
                {
                    Console.Error.WriteLine(errorPrefix + ex.Message);
                    _tcpFailedLogged = true;
                }
                ResetTcp();
            }
        }

        public void SendOscFloats(string address, params float[] args)
        {
            byte[] msg = EncodeOscFloats(address, args);
            try
            {
                _udp.Send(msg, msg.Length, _udpEndpoint);
                _udpFailedLogged = false;
            }
            catch (Exception ex)
            {
                if (!_udpFailedLogged)
                {
                    Console.Error.WriteLine("OSC UDP send failed: " + ex.Message);
                    _udpFailedLogged = true;
                }
            }
        }

        public void Dispose()
        {
            lock (_tcpLock)
            {
                ResetTcp();
            }
            _udp.Close();
        }

        private static int ValidateColorArgs(uint width, uint height, byte[] rgba)
        {
            if (width == 0 || height == 0 || width > MaxFrameWidth || height > MaxFrameHeight)
            {
                throw new ArgumentOutOfRangeException("width", "Color frame dimensions out of allowed range.");
            }
            if (rgba == null)
            {
                throw new ArgumentNullException("rgba");
            }
            int px = checked((int)(width * height));
            int expected = checked(px * 4);
            if (rgba.Length != expected)
            {
                throw new ArgumentException("RGBA length must equal width * height * 4.", "rgba");
            }
            int total = checked(ColorHeaderBytes + expected);
            if (total > MaxPayloadBytes)
            {
                throw new ArgumentException("Encoded color frame exceeds maximum payload size.");
            }
            return total;
        }

        private static void WriteColorFrameInto(
            byte[] dst,
            int offset,
            SensorKind sensor,
            uint width,
            uint height,
            ulong timestampMs,
            byte[] rgba)
        {
            Buffer.BlockCopy(ColorMagic, 0, dst, offset, 4);
            WriteUInt16LE(dst, offset + 4, ProtocolVersion);
            dst[offset + 6] = (byte)sensor;
            dst[offset + 7] = 0;
            WriteUInt32LE(dst, offset + 8, width);
            WriteUInt32LE(dst, offset + 12, height);
            WriteUInt64LE(dst, offset + 16, timestampMs);
            Buffer.BlockCopy(rgba, 0, dst, offset + ColorHeaderBytes, rgba.Length);
        }

        private static int ValidateFrameArgs(uint width, uint height, byte[] silhouette, ushort[] depthMm)
        {
            if (width == 0 || height == 0 || width > MaxFrameWidth || height > MaxFrameHeight)
            {
                throw new ArgumentOutOfRangeException("width", "Frame dimensions out of allowed range.");
            }
            if (silhouette == null)
            {
                throw new ArgumentNullException("silhouette");
            }
            int px = checked((int)(width * height));
            if (silhouette.Length != px)
            {
                throw new ArgumentException("Silhouette length must equal width * height.", "silhouette");
            }
            bool hasDepth = depthMm != null && depthMm.Length > 0;
            if (hasDepth && depthMm.Length != px)
            {
                throw new ArgumentException("Depth buffer length must equal width * height.", "depthMm");
            }
            int depthBytes = hasDepth ? px * 2 : 0;
            int total = HeaderBytes + px + depthBytes;
            if (total > MaxPayloadBytes)
            {
                throw new ArgumentException("Encoded depth frame exceeds maximum payload size.");
            }
            return total;
        }

        private static void WriteDepthFrameInto(
            byte[] dst,
            int offset,
            SensorKind sensor,
            uint width,
            uint height,
            ulong timestampMs,
            byte[] silhouette,
            ushort[] depthMm)
        {
            int px = silhouette.Length;
            bool hasDepth = depthMm != null && depthMm.Length > 0;
            int depthBytes = hasDepth ? px * 2 : 0;
            byte flags = (byte)(FlagSilhouette | (hasDepth ? FlagDepthMm : 0));

            Buffer.BlockCopy(Magic, 0, dst, offset, 4);
            WriteUInt16LE(dst, offset + 4, ProtocolVersion);
            dst[offset + 6] = (byte)sensor;
            dst[offset + 7] = flags;
            WriteUInt32LE(dst, offset + 8, width);
            WriteUInt32LE(dst, offset + 12, height);
            WriteUInt64LE(dst, offset + 16, timestampMs);
            WriteUInt32LE(dst, offset + 24, (uint)px);
            WriteUInt32LE(dst, offset + 28, (uint)depthBytes);

            int silOffset = offset + HeaderBytes;
            Buffer.BlockCopy(silhouette, 0, dst, silOffset, px);

            if (hasDepth)
            {
                int depthOffset = silOffset + px;
                if (BitConverter.IsLittleEndian)
                {
                    Buffer.BlockCopy(depthMm, 0, dst, depthOffset, depthBytes);
                }
                else
                {
                    for (int i = 0; i < px; i++)
                    {
                        WriteUInt16LE(dst, depthOffset + (i * 2), depthMm[i]);
                    }
                }
            }
        }

        private void EnsureTcp()
        {
            if (_tcp != null && _tcp.Connected && _stream != null)
            {
                return;
            }
            if (_reconnectCooldownActive && _reconnectClock.ElapsedMilliseconds < ReconnectCooldownMs)
            {
                return;
            }
            ResetTcp();
            _reconnectCooldownActive = true;
            _reconnectClock.Restart();

            TcpClient client = new TcpClient();
            try
            {
                client.NoDelay = true;
                client.SendBufferSize = TcpSendBufferBytes;
                client.SendTimeout = 2000;
                IAsyncResult ar = client.BeginConnect(_tcpEndpoint.Address, _tcpEndpoint.Port, null, null);
                WaitHandle waitHandle = ar.AsyncWaitHandle;
                try
                {
                    if (!waitHandle.WaitOne(500, false))
                    {
                        throw new SocketException((int)SocketError.TimedOut);
                    }
                    client.EndConnect(ar);
                }
                finally
                {
                    waitHandle.Close();
                }
                _stream = client.GetStream();
                _tcp = client;
                if (_tcpFailedLogged)
                {
                    Console.Error.WriteLine("Depth TCP connection restored.");
                    _tcpFailedLogged = false;
                }
            }
            catch
            {
                try
                {
                    client.Close();
                }
                catch (Exception closeEx)
                {
                    Console.Error.WriteLine("Depth TCP client close failed: " + closeEx.Message);
                }
                throw;
            }
        }

        private void ResetTcp()
        {
            if (_stream != null)
            {
                try
                {
                    _stream.Dispose();
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("Depth TCP stream dispose failed: " + ex.Message);
                }
                _stream = null;
            }
            if (_tcp != null)
            {
                try
                {
                    _tcp.Close();
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("Depth TCP client close failed: " + ex.Message);
                }
                _tcp = null;
            }
        }

        private static byte[] PadOscString(string text)
        {
            byte[] utf8 = Encoding.UTF8.GetBytes(text);
            int padded = ((utf8.Length + 1) + 3) & ~3;
            byte[] buf = new byte[padded];
            Buffer.BlockCopy(utf8, 0, buf, 0, utf8.Length);
            return buf;
        }

        internal static void WriteUInt16LE(byte[] dst, int offset, ushort value)
        {
            dst[offset] = (byte)(value & 0xFF);
            dst[offset + 1] = (byte)((value >> 8) & 0xFF);
        }

        internal static void WriteUInt32LE(byte[] dst, int offset, uint value)
        {
            dst[offset] = (byte)(value & 0xFF);
            dst[offset + 1] = (byte)((value >> 8) & 0xFF);
            dst[offset + 2] = (byte)((value >> 16) & 0xFF);
            dst[offset + 3] = (byte)((value >> 24) & 0xFF);
        }

        internal static void WriteUInt64LE(byte[] dst, int offset, ulong value)
        {
            WriteUInt32LE(dst, offset, (uint)(value & 0xFFFFFFFFUL));
            WriteUInt32LE(dst, offset + 4, (uint)(value >> 32));
        }

        internal static void WriteSingleBE(byte[] dst, int offset, float value)
        {
            byte[] raw = BitConverter.GetBytes(value);
            if (BitConverter.IsLittleEndian)
            {
                dst[offset] = raw[3];
                dst[offset + 1] = raw[2];
                dst[offset + 2] = raw[1];
                dst[offset + 3] = raw[0];
            }
            else
            {
                dst[offset] = raw[0];
                dst[offset + 1] = raw[1];
                dst[offset + 2] = raw[2];
                dst[offset + 3] = raw[3];
            }
        }
    }
}
