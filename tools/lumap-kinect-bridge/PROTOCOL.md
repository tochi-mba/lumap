# lumap External Depth & Body Wire Protocol (`LMDP` v1)

This specification defines the local IPC protocol shared by `lumap`
(`crates/lumap-vision/src/depth_input.rs` and `crates/lumap-sources/src/live_input/depth_bridge.rs`)
and external sensor bridges such as `lumap-kinect-bridge`.

## 1. Transport

- **TCP depth stream (`127.0.0.1:9470` default):**
  Each message is framed as `[4-byte u32 LE payload_len][LMDP binary frame]`.
  Hard ceiling: `8 MiB + 64` bytes. Supports full `640x480` (Kinect v1) and `512x424` (Kinect v2)
  silhouettes plus 16-bit depth maps.
- **UDP datagrams (`127.0.0.1:9471` default):**
  Accepts `/lumap/bridge/...` OSC messages (<= 4096 bytes) or compact `LMDP` frames.

## 2. Binary `LMDP` v1 Frame Header (32 bytes, little-endian)

| Offset | Size | Field | Description |
|---|---|---|---|
| 0 | 4 | `magic` | ASCII `LMDP` (`0x4C 0x4D 0x44 0x50`) |
| 4 | 2 | `version` | `1` (`u16` LE) |
| 6 | 1 | `sensor_kind` | `0` Generic, `1` Kinect v1 (`640x480`), `2` Kinect v2 (`512x424`), `3` LiDAR, `4` RealSense |
| 7 | 1 | `flags` | Bit `0`: `1` = 8-bit silhouette present (required); Bit `1`: `2` = 16-bit depth mm present |
| 8 | 4 | `width` | Frame width in pixels (`1..=1920`) |
| 12 | 4 | `height` | Frame height in pixels (`1..=1080`) |
| 16 | 8 | `timestamp_ms` | Sender monotonic timestamp (`u64` LE) |
| 24 | 4 | `silhouette_len` | Must equal `width * height` |
| 28 | 4 | `depth_bytes_len` | Must equal `width * height * 2` when flag bit `1` is set, else `0` |

Payload immediately follows the 32-byte header:
1. `silhouette`: `[u8; width * height]` (`0` = background, `>0` = person/foreground).
2. `depth_mm` (optional): `[u16 LE; width * height]` in millimetres (`0` = no return).

## 3. Bridge OSC Addresses (UDP `9471`)

| Address | Arguments (floats) | Notes |
|---|---|---|
| `/lumap/bridge/body/<b>/joint/<j>` | `[x, y, z_m, confidence]` | `b` in `0..5`, `j` in `0..24`, `x, y` normalised `0..1` |
| `/lumap/bridge/body/<b>/hand/<h>` | `[x, y, pinch, z_m, confidence]` | `b` in `0..5`, `h` in `0..1`, `pinch` `0` or `1` |
| `/lumap/bridge/touch/<id>` | `[x, y, depth_m_or_strength, touching]` | Plane-calibrated wall touch (`1-3 cm` proximity band -> `touching = 1`) |
| `/lumap/bridge/viewer/0` | `[x, y, z, yaw, pitch, seen]` | Head/eye pose (`yaw, pitch` in radians) |
| `/lumap/bridge/ping` | `[1.0]` | Keepalive heartbeat |

## 4. Watchdog & Parent PID Safety

- If no frame or bridge OSC packet arrives within **1.5 seconds**, lumap clears the external depth
  mask/skeleton state and falls back seamlessly to standard RGB webcam tracking.
- The sidecar receives `--parent-pid <pid>` and exits immediately if lumap exits or crashes so no
  USB sensor stays locked.
- The helper also accepts newline-delimited live control commands on `stdin` (`TILT <deg>` for
  Kinect v1 clamped to `-27..27` with a 1.2 s cooldown, and `WALL_Z <meters>` for proximity
  touch calibration).
- When previously tracked joints, hands, touches, or the viewer head disappear from a new body
  frame, the helper emits explicit zero-confidence / release packets (`confidence = 0`,
  `touching = 0`, `seen = 0`).
