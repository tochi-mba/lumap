using System;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading;
using UnityEngine;
using UnityEngine.Events;

namespace Lumap.GameMode
{
    /// <summary>
    /// Zero-dependency UDP OSC receiver for lumap's Game Mode vision bridge.
    /// Listens on <see cref="listenPort"/> for:
    /// - <c>/lumap/zone/&lt;id&gt;</c> (float 0..1)
    /// - <c>/lumap/point/0</c> (x, y, strength — normalised 0..1)
    /// - <c>/lumap/hand/0</c> (x, y, pinching — normalised 0..1)
    /// </summary>
    public class LumapVisionOsc : MonoBehaviour
    {
        [Tooltip("Must match Vision OSC port in lumap's Game Mode card (default 9001).")]
        public int listenPort = 9001;

        [Serializable]
        public class ZoneEvent : UnityEvent<string, float> { }

        [Serializable]
        public class PointEvent : UnityEvent<Vector2, float> { }

        [Serializable]
        public class SurfaceEvent : UnityEvent<string, Vector2, float> { }

        public ZoneEvent onZoneChanged = new ZoneEvent();
        public PointEvent onPointMoved = new PointEvent();
        public PointEvent onHandMoved = new PointEvent();
        public SurfaceEvent onSurfaceHit = new SurfaceEvent();
        public SurfaceEvent onSurfaceHover = new SurfaceEvent();
        public UnityEvent onStageReload = new UnityEvent();

        readonly ConcurrentQueue<(string addr, float[] args)> _queue = new ConcurrentQueue<(string, float[])>();
        UdpClient _client;
        Thread _thread;
        volatile bool _running;

        void OnEnable()
        {
            try
            {
                _client = new UdpClient(listenPort);
                _running = true;
                _thread = new Thread(ReceiveLoop) { IsBackground = true, Name = "lumap-vision-osc" };
                _thread.Start();
            }
            catch (Exception e)
            {
                Debug.LogWarning($"[LumapVisionOsc] Could not bind UDP port {listenPort}: {e.Message}");
            }
        }

        void OnDisable()
        {
            _running = false;
            try { _client?.Close(); } catch { /* closing socket unblocks Receive */ }
            _client = null;
        }

        void Update()
        {
            while (_queue.TryDequeue(out var msg))
            {
                if (msg.addr.StartsWith("/lumap/zone/", StringComparison.Ordinal) && msg.args.Length >= 1)
                {
                    string zoneId = msg.addr.Substring("/lumap/zone/".Length);
                    onZoneChanged?.Invoke(zoneId, msg.args[0]);
                }
                else if (msg.addr == "/lumap/point/0" && msg.args.Length >= 3)
                {
                    onPointMoved?.Invoke(new Vector2(msg.args[0], msg.args[1]), msg.args[2]);
                }
                else if (msg.addr == "/lumap/hand/0" && msg.args.Length >= 3)
                {
                    onHandMoved?.Invoke(new Vector2(msg.args[0], msg.args[1]), msg.args[2]);
                }
                else if (msg.addr == "/lumap/stage/reload")
                {
                    onStageReload?.Invoke();
                }
                else if (msg.addr.StartsWith("/lumap/surface/", StringComparison.Ordinal) && msg.args.Length >= 3)
                {
                    string rest = msg.addr.Substring("/lumap/surface/".Length);
                    int slash = rest.LastIndexOf('/');
                    if (slash > 0)
                    {
                        string surfaceId = rest.Substring(0, slash);
                        string verb = rest.Substring(slash + 1);
                        Vector2 uv = new Vector2(msg.args[0], msg.args[1]);
                        if (verb == "hit")
                        {
                            onSurfaceHit?.Invoke(surfaceId, uv, msg.args[2]);
                        }
                        else if (verb == "hover")
                        {
                            onSurfaceHover?.Invoke(surfaceId, uv, msg.args[2]);
                        }
                    }
                }
            }
        }

        void ReceiveLoop()
        {
            IPEndPoint any = new IPEndPoint(IPAddress.Any, 0);
            while (_running && _client != null)
            {
                try
                {
                    byte[] data = _client.Receive(ref any);
                    if (TryParseOscMessage(data, out string addr, out float[] args))
                    {
                        _queue.Enqueue((addr, args));
                    }
                }
                catch (SocketException)
                {
                    if (!_running) break;
                }
                catch (ObjectDisposedException)
                {
                    break;
                }
            }
        }

        static bool TryParseOscMessage(byte[] data, out string address, out float[] floats)
        {
            address = null;
            floats = Array.Empty<float>();
            int offset = 0;
            address = ReadOscString(data, ref offset);
            if (string.IsNullOrEmpty(address) || offset >= data.Length)
            {
                return false;
            }
            string types = ReadOscString(data, ref offset);
            if (string.IsNullOrEmpty(types) || types[0] != ',')
            {
                return false;
            }
            int count = types.Length - 1;
            floats = new float[count];
            for (int i = 0; i < count; i++)
            {
                if (types[i + 1] == 'f' && offset + 4 <= data.Length)
                {
                    byte[] be = { data[offset + 3], data[offset + 2], data[offset + 1], data[offset] };
                    floats[i] = BitConverter.ToSingle(be, 0);
                    offset += 4;
                }
                else
                {
                    return false;
                }
            }
            return true;
        }

        static string ReadOscString(byte[] data, ref int offset)
        {
            int start = offset;
            while (offset < data.Length && data[offset] != 0)
            {
                offset++;
            }
            if (offset >= data.Length)
            {
                return null;
            }
            string value = Encoding.UTF8.GetString(data, start, offset - start);
            offset++; // skip null terminator
            offset = (offset + 3) & ~3; // 4-byte OSC alignment
            return value;
        }
    }
}
