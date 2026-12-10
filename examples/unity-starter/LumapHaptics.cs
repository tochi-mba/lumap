using System;
using System.Globalization;
using System.Net.Sockets;
using System.Text;
using UnityEngine;

namespace Lumap.GameMode
{
    /// <summary>
    /// One-line dual-motor controller vibration sender for lumap's DS4Windows / XInput bridge.
    /// Sends <c>/game/rumble</c> OSC UDP packets to lumap (default <c>127.0.0.1:9000</c>),
    /// which forwards motor pulses to connected DualShock 4 / XInput controllers and honours
    /// lumap's blackout and strength settings.
    /// </summary>
    public class LumapHaptics : MonoBehaviour
    {
        [Header("lumap OSC Target")]
        public string host = "127.0.0.1";
        public int port = 9000;

        static LumapHaptics _instance;
        UdpClient _udp;

        void Awake()
        {
            _instance = this;
            _udp = new UdpClient();
        }

        void OnDisable()
        {
            SendRumble("stop");
            SendLightbar("off");
        }

        void OnApplicationQuit()
        {
            SendRumble("stop");
            SendLightbar("off");
            _udp?.Dispose();
            _udp = null;
        }

        /// <summary>Crisp paddle / UI tap pulse.</summary>
        public static void Tap() => SendPreset("tap");

        /// <summary>Strong dual-motor rumble when breaking a brick or hitting a target.</summary>
        public static void Brick() => SendPreset("brick");

        /// <summary>Fast 14 Hz modulated shimmer for portals and power-ups.</summary>
        public static void Portal() => SendPreset("portal");

        /// <summary>Pulsing 8 Hz celebration for clearing a door or boss wave.</summary>
        public static void Door() => SendPreset("door");

        /// <summary>Strong long slam pulse for damage or life lost.</summary>
        public static void Heavy() => SendPreset("heavy");

        /// <summary>Slow 3 Hz heartbeat pulse for tension / low health.</summary>
        public static void Heartbeat() => SendPreset("heartbeat");

        /// <summary>Full-power 100% dual-motor pulse for 500ms.</summary>
        public static void Max() => SendPreset("max");

        /// <summary>Stops both motors immediately.</summary>
        public static void Stop() => SendPreset("stop");

        /// <summary>
        /// Custom dual-motor modulated pulse (<paramref name="left"/>/<paramref name="right"/> 0..1,
        /// duration clamped to 4000ms, <paramref name="rateHz"/> 0 = solid or 1..30 Hz rhythmic pulse).
        /// </summary>
        public static void Pulse(float left, float right, int durationMs = 220, float rateHz = 0f)
        {
            float l = Mathf.Clamp01(left);
            float r = Mathf.Clamp01(right);
            int ms = Mathf.Clamp(durationMs, 0, 4000);
            float hz = Mathf.Clamp(rateHz, 0f, 30f);
            string spec = string.Format(
                CultureInfo.InvariantCulture,
                "{0:F2},{1:F2},{2},{3:F1}",
                l,
                r,
                ms,
                hz
            );
            SendPreset(spec);
        }

        /// <summary>Sets DualShock 4 lightbar colour from a Unity <see cref="Color"/> + optional flash timing.</summary>
        public static void SetLightbar(Color color, byte flashOn = 0, byte flashOff = 0)
        {
            Color32 c = color;
            SetLightbarRgb(c.r, c.g, c.b, flashOn, flashOff);
        }

        /// <summary>Sets DualShock 4 lightbar RGB (`0..255`) + optional hardware flash on/off (`0` = solid).</summary>
        public static void SetLightbarRgb(byte r, byte g, byte b, byte flashOn = 0, byte flashOff = 0)
        {
            SendLightbarSpec(string.Format(
                CultureInfo.InvariantCulture,
                "{0},{1},{2},{3},{4}",
                r,
                g,
                b,
                flashOn,
                flashOff
            ));
        }

        /// <summary>Turns off the DualShock 4 lightbar LED.</summary>
        public static void LightbarOff() => SendLightbarSpec("off");

        /// <summary>Advances lumap's show cue list cleanly when a game event hits.</summary>
        public static void NextCue() => SendOscFloat("/cue/go", 1f);

        /// <summary>Triggers a specific cue id in lumap's show.</summary>
        public static void TriggerCue(string cueId)
        {
            if (!string.IsNullOrEmpty(cueId))
            {
                SendOscFloat($"/cue/{cueId}/go", 1f);
            }
        }

        /// <summary>Stops active cue playback in lumap.</summary>
        public static void StopCue() => SendOscFloat("/cue/stop", 1f);

        /// <summary>Dispatches a lumap notification banner / IFTTT automation trigger.</summary>
        public static void Notify(string topic, string message)
        {
            if (_instance != null && !string.IsNullOrEmpty(topic))
            {
                _instance.SendOsc($"/notify/{topic}", message ?? string.Empty);
            }
        }

        /// <summary>Toggles room blackout in lumap.</summary>
        public static void SetBlackout(bool on)
        {
            if (_instance != null)
            {
                _instance.SendOscBool("/show/blackout", on);
            }
        }

        static void SendOscFloat(string address, float value)
        {
            if (_instance != null)
            {
                _instance.SendOscFloatPacket(address, value);
            }
        }

        static void SendPreset(string spec)
        {
            if (_instance != null)
            {
                _instance.SendRumble(spec);
            }
        }

        static void SendLightbarSpec(string spec)
        {
            if (_instance != null)
            {
                _instance.SendLightbar(spec);
            }
        }

        public void SendRumble(string spec)
        {
            SendOsc("/game/rumble", spec);
        }

        public void SendLightbar(string spec)
        {
            SendOsc("/game/lightbar", spec);
        }

        void SendOsc(string address, string spec)
        {
            SendRaw(EncodeOscString(address, spec));
        }

        void SendOscFloatPacket(string address, float value)
        {
            SendRaw(EncodeOscFloat(address, value));
        }

        void SendOscBool(string address, bool value)
        {
            SendRaw(EncodeOscBool(address, value));
        }

        void SendRaw(byte[] pkt)
        {
            if (_udp == null || string.IsNullOrEmpty(host) || port <= 0)
            {
                return;
            }
            try
            {
                _udp.Send(pkt, pkt.Length, host, port);
            }
            catch
            {
                // Non-blocking best-effort UDP; never stall Unity's frame loop.
            }
        }

        static byte[] EncodeOscFloat(string address, float value)
        {
            int addrLen = PaddedLen(address);
            int tagLen = PaddedLen(",f");
            byte[] buf = new byte[addrLen + tagLen + 4];
            WritePadded(buf, 0, address);
            WritePadded(buf, addrLen, ",f");
            byte[] le = BitConverter.GetBytes(value);
            buf[addrLen + tagLen] = le[3];
            buf[addrLen + tagLen + 1] = le[2];
            buf[addrLen + tagLen + 2] = le[1];
            buf[addrLen + tagLen + 3] = le[0];
            return buf;
        }

        static byte[] EncodeOscBool(string address, bool value)
        {
            int addrLen = PaddedLen(address);
            string tag = value ? ",T" : ",F";
            int tagLen = PaddedLen(tag);
            byte[] buf = new byte[addrLen + tagLen];
            WritePadded(buf, 0, address);
            WritePadded(buf, addrLen, tag);
            return buf;
        }

        static byte[] EncodeOscString(string address, string arg)
        {
            int addrLen = PaddedLen(address);
            int tagLen = PaddedLen(",s");
            int argLen = PaddedLen(arg);
            byte[] buf = new byte[addrLen + tagLen + argLen];
            WritePadded(buf, 0, address);
            WritePadded(buf, addrLen, ",s");
            WritePadded(buf, addrLen + tagLen, arg);
            return buf;
        }

        static int PaddedLen(string s)
        {
            int raw = Encoding.UTF8.GetByteCount(s) + 1;
            return (raw + 3) & ~3;
        }

        static void WritePadded(byte[] dst, int offset, string s)
        {
            byte[] bytes = Encoding.UTF8.GetBytes(s);
            Array.Copy(bytes, 0, dst, offset, bytes.Length);
        }
    }
}
