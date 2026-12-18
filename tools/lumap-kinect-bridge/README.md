# lumap-kinect-bridge (Optional Windows Dark-Room Sidecar)

Standalone C# / .NET 8 sidecar outside the Cargo workspace so lumap's Rust codebase stays
`#![forbid(unsafe_code)]` and cross-platform across Windows, macOS, and Linux.

## Supported Hardware

| Sensor | SDK | Depth & Mask | Skeletons | USB & Power |
|---|---|---|---|---|
| **Kinect v1** (Xbox 360 / Microsoft 1414) | Kinect for Windows SDK v1.8 | `640x480` depth + player-index mask + IR | 2 full skeletons + 6 player positions | USB 2.0 + external 12V adapter |
| **Kinect v2** (Xbox One / Windows v2) | Kinect for Windows SDK v2.0 | `512x424` ToF depth + `BodyIndexFrame` + IR | 6 full skeletons + `FaceFrame` head pose | Dedicated USB 3.0 + Xbox One PC Adapter |

## Build & Install

```powershell
cd tools\lumap-kinect-bridge
dotnet publish -c Release -r win-x64 --self-contained false
```

Copy `lumap-kinect-bridge.exe` beside `lumap.exe`. When enabled, lumap launches it hidden with
`--parent-pid <pid> --depth-port 9470 --osc-port 9471`, and the sidecar self-terminates if lumap
exits or crashes. See `PROTOCOL.md` for wire format details.
