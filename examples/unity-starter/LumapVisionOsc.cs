using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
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
    /// - <c>/lumap/stage/point/0</c> (x, y, strength, seen) and <c>/lumap/stage/hand/0</c> (x, y,
    ///   pinching, seen): a light and a hand where they are on the stage, 0..1 from the top left;
    ///   seen is 0 once when it is gone
    /// - <c>/lumap/player/&lt;seat&gt;/here</c>, <c>colour</c>, <c>move</c>, <c>press</c>: every controller
    ///   in a player's seat
    /// - <c>/lumap/point/0</c> and <c>/lumap/hand/0</c>: the same two in the camera's own picture
    /// - <c>/lumap/hello</c>, answered with <c>/game/hello</c>, so lumap can say that the game hears it
    /// - <c>/lumap/gamepad/steer</c> (-1..1), <c>/lumap/gamepad/pointer</c> (0..1),
    ///   <c>/lumap/gamepad/launch</c> and <c>/lumap/gamepad/restart</c> from the phone remote's gamepad
    /// </summary>
    public class LumapVisionOsc : MonoBehaviour
    {
        [Tooltip("Must match Vision OSC port in lumap's Game Mode card (default 9001).")]
        public int listenPort = 9001;

        [Tooltip("lumap's own OSC port, for the answer to its hello (in lumap: Control from other apps (OSC), Start listening).")]
        public int lumapPort = 9000;

        [Serializable]
        public class ZoneEvent : UnityEvent<string, float> { }

        [Serializable]
        public class PointEvent : UnityEvent<Vector2, float> { }

        public ZoneEvent onZoneChanged = new ZoneEvent();
        public PointEvent onPointMoved = new PointEvent();
        public PointEvent onHandMoved = new PointEvent();

        [Serializable]
        public class AxisEvent : UnityEvent<float> { }

        [Serializable]
        public class SeenEvent : UnityEvent<Vector2, bool> { }

        [Serializable]
        public class PlayerStickEvent : UnityEvent<int, Vector2> { }

        [Serializable]
        public class PlayerPressEvent : UnityEvent<int, bool> { }

        [Header("On the stage (0..1 from the top left)")]
        public SeenEvent onStagePoint = new SeenEvent();
        public SeenEvent onStageHand = new SeenEvent();

        [Header("Players (by seat, from 1)")]
        public PlayerStickEvent onPlayerMove = new PlayerStickEvent();
        public PlayerPressEvent onPlayerPress = new PlayerPressEvent();
        public PlayerPressEvent onPlayerHere = new PlayerPressEvent();

        /// <summary>The colour lumap gives each seat that has a controller.</summary>
        public readonly Dictionary<int, Color> PlayerColours = new Dictionary<int, Color>();

        [Header("Phone remote gamepad")]
        public AxisEvent onGamepadSteer = new AxisEvent();
        public AxisEvent onGamepadPointer = new AxisEvent();
        public UnityEvent onGamepadLaunch = new UnityEvent();
        public UnityEvent onGamepadRestart = new UnityEvent();

        /// <summary>Latest phone steer (-1..1), held until the next message.</summary>
        public float GamepadSteer { get; private set; }
        /// <summary>Latest phone touch-pad position along the picture (0..1).</summary>
        public float GamepadPointer { get; private set; } = 0.5f;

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
                else if (msg.addr == "/lumap/hello")
                {
                    AnswerHello();
                }
                else if (msg.addr == "/lumap/stage/point/0" && msg.args.Length >= 4)
                {
                    onStagePoint?.Invoke(new Vector2(msg.args[0], msg.args[1]), msg.args[3] > 0.5f);
                }
                else if (msg.addr == "/lumap/stage/hand/0" && msg.args.Length >= 4)
                {
                    onStageHand?.Invoke(new Vector2(msg.args[0], msg.args[1]), msg.args[3] > 0.5f);
                }
                else if (msg.addr.StartsWith("/lumap/player/", StringComparison.Ordinal))
                {
                    HearPlayer(msg.addr, msg.args);
                }
                else if (msg.addr == "/lumap/point/0" && msg.args.Length >= 3)
                {
                    onPointMoved?.Invoke(new Vector2(msg.args[0], msg.args[1]), msg.args[2]);
                }
                else if (msg.addr == "/lumap/hand/0" && msg.args.Length >= 3)
                {
                    onHandMoved?.Invoke(new Vector2(msg.args[0], msg.args[1]), msg.args[2]);
                }
                else if (msg.addr == "/lumap/gamepad/steer" && msg.args.Length >= 1)
                {
                    GamepadSteer = Mathf.Clamp(msg.args[0], -1f, 1f);
                    onGamepadSteer?.Invoke(GamepadSteer);
                }
                else if (msg.addr == "/lumap/gamepad/pointer" && msg.args.Length >= 1)
                {
                    GamepadPointer = Mathf.Clamp01(msg.args[0]);
                    onGamepadPointer?.Invoke(GamepadPointer);
                }
                else if (msg.addr == "/lumap/gamepad/launch")
                {
                    onGamepadLaunch?.Invoke();
                }
                else if (msg.addr == "/lumap/gamepad/restart")
                {
                    onGamepadRestart?.Invoke();
                }
            }
        }

        /// <summary>/lumap/player/&lt;seat&gt;/&lt;what&gt;</summary>
        void HearPlayer(string addr, float[] args)
        {
            string[] parts = addr.Split('/');
            if (parts.Length != 5 || !int.TryParse(parts[3], out int seat) || args.Length < 1)
            {
                return;
            }
            switch (parts[4])
            {
                case "move" when args.Length >= 2:
                    onPlayerMove?.Invoke(seat, new Vector2(args[0], args[1]));
                    break;
                case "press":
                    onPlayerPress?.Invoke(seat, args[0] > 0.5f);
                    break;
                case "colour" when args.Length >= 3:
                    PlayerColours[seat] = new Color(args[0], args[1], args[2]);
                    break;
                case "here":
                    if (args[0] <= 0.5f)
                    {
                        PlayerColours.Remove(seat);
                    }
                    onPlayerHere?.Invoke(seat, args[0] > 0.5f);
                    break;
            }
        }

        static readonly byte[] Hello =
        {
            (byte)'/', (byte)'g', (byte)'a', (byte)'m', (byte)'e', (byte)'/', (byte)'h', (byte)'e',
            (byte)'l', (byte)'l', (byte)'o', 0, (byte)',', (byte)'f', 0, 0, 0x3F, 0x80, 0, 0
        };

        void AnswerHello()
        {
            try
            {
                _client?.Send(Hello, Hello.Length, "127.0.0.1", lumapPort);
            }
            catch (SocketException)
            {
                // lumap is not listening.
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
