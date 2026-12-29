# lumap-kinect-bridge (Stub - Not Built Into lumap)

This is a stub. It does not read a sensor. lumap does not start it.

Standalone C# / .NET 8 prototype kept outside the Cargo workspace so lumap's Rust codebase stays
`#![forbid(unsafe_code)]` and cross-platform across Windows, macOS, and Linux. Both backends
currently send empty masks and a ping in a loop and never read a Kinect sensor, CI does not build
it, and the installer does not ship it.

## Planned Hardware (Not Implemented)

| Sensor | SDK | Depth & Mask | Skeletons | USB & Power |
|---|---|---|---|---|
| **Kinect v1** (Xbox 360 / Microsoft 1414) | Kinect for Windows SDK v1.8 | `640x480` depth + player-index mask + IR | 2 full skeletons + 6 player positions | USB 2.0 + external 12V adapter |
| **Kinect v2** (Xbox One / Windows v2) | Kinect for Windows SDK v2.0 | `512x424` ToF depth + `BodyIndexFrame` + IR | 6 full skeletons + `FaceFrame` head pose | Dedicated USB 3.0 + Xbox One PC Adapter |

## Wire Protocol Note

See `PROTOCOL.md` for the draft wire format. Do not rely on this stub for real hardware until
real sensor capture, CI builds, and installer packaging are implemented.
