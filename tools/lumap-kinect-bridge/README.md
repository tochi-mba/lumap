# lumap-kinect-bridge

Standalone Windows x64 helper that captures live depth, player silhouettes, 3D skeletons,
hands, viewer head position, and wall-plane proximity touches from real Microsoft Kinect v1
(Xbox 360) and Kinect v2 (Xbox One) sensors and streams them to `lumap` over localhost.

## Zero-Dependency C# 5 Build

All `.cs` sources are written strictly in classic C# 5 so they compile cleanly with Windows'
built-in `.NET Framework 4.8` compiler into a tiny standalone executable with zero `.NET 8`
runtime install required and native compatibility with `.NET Framework 4.0` `Microsoft.Kinect.dll`
v1.8 and v2.0 assemblies:

```powershell
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" `
    /nologo /target:exe /platform:x64 /optimize+ `
    /out:lumap-kinect-bridge.exe `
    tools\lumap-kinect-bridge\Program.cs `
    tools\lumap-kinect-bridge\WireProtocol.cs `
    tools\lumap-kinect-bridge\KinectV1Backend.cs `
    tools\lumap-kinect-bridge\KinectV2Backend.cs
```

`installer\build.ps1` compiles this executable directly into the installer and portable zip
payload and verifies it with `--self-test`. `installer\smoke-test.ps1` verifies it after install.

## Supported Hardware

| Sensor | SDK (loaded via reflection) | Depth & Mask | Skeletons | USB & Power |
|---|---|---|---|---|
| **Kinect v1** (Xbox 360 / Microsoft 1414) | Kinect for Windows SDK v1.8 (`Microsoft.Kinect` 1.8.0.0) | `640x480` depth + 3-bit player-index mask | Up to 6 slots (2 full skeletons), 20 joints | USB 2.0 + external 12V adapter |
| **Kinect v2** (Xbox One / Windows v2) | Kinect for Windows SDK v2.0 (`Microsoft.Kinect` 2.0.0.0) | `512x424` ToF depth + `BodyIndexFrame` mask | Up to 6 full skeletons, 25 joints + `HandState` pinch | Dedicated USB 3.0 + Xbox One PC Adapter |

Both backends resolve `Microsoft.Kinect.dll` dynamically from the GAC, standard SDK install
folders, or `KINECTSDK10_DIR` / `KINECTSDK20_DIR`. If no SDK or sensor is present, the helper
prints a plain-English diagnostic to stderr and exits cleanly with code `2`. Exit code `3`
means more than one Kinect was detected under `--sensor auto` (pass `--sensor v1` or
`--sensor v2`). Exit code `4` means stream startup failed or the sensor disconnected or hit
sustained read errors while running.

## Command-Line Flags

- `--self-test`: verifies `LMDP` v1 header bytes, TCP length prefixing, and OSC big-endian float encoding, then exits `0`.
- `--probe`: checks installed Kinect v1/v2 runtimes and sensors, prints status lines, and exits `0` if ready or `2` otherwise.
- `--sensor auto|v1|v2`: selects which backend to probe or open (default `auto`).
- `--wall-z <meters>`: wall-plane distance for proximity touch detection (default `2.2`).
- `--touch-min-m <meters>`: inner touch distance band from the wall plane (default `0.01`).
- `--touch-max-m <meters>`: outer touch distance band from the wall plane (default `0.03`).
- `--depth-port <port>`: localhost TCP port for `LMDP` v1 frames (default `9470`).
- `--osc-port <port>`: localhost UDP port for `/lumap/bridge/...` OSC messages (default `9471`).
- `--parent-pid <pid>`: exits automatically when the parent `lumap` process exits.

## Live Control Commands (stdin)

While running, the helper listens on `stdin` for newline-delimited commands using invariant
culture formatting:

- `TILT <deg>`: adjusts Kinect v1 motor elevation angle (clamped `-27..27` with a 1.2 s cooldown; safe no-op on Kinect v2).
- `WALL_Z <meters>`: updates the wall-plane distance used for proximity touch detection.

## Wire Protocol

See `PROTOCOL.md` for the `LMDP` v1 binary header layout and `/lumap/bridge/...` OSC addresses.
