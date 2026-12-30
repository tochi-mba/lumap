---
updated: 2026-12-30
related: [platforms.md, ../rig/camera.md]
---
# System requirements

The computer, graphics, camera and network lumap needs.

What a computer needs to run lumap, and what lumap brings with it. Everything here is either
enforced by the installer or the code, or listed in the platform table (`docs/platforms.json`).

## Operating system

- **Windows 10 (version 1809, build 17763) or later, or Windows 11, 64-bit (x64).** The installer
  refuses anything older or 32-bit. It installs for you only and needs no administrator rights.
- macOS and Linux: lumap is built and tested on both on every change, but there is no installer
  for them yet, and some features are planned rather than ready (see
  [what is not supported yet](#not-supported-yet)). Shows are made on Windows.

## Graphics

- A graphics card with a DirectX 12 driver on Windows (lumap uses DirectX 12 there unless
  the `WGPU_BACKEND` environment variable says otherwise). On macOS it uses Metal, on Linux
  Vulkan. These are the parts of each system through which programs use the graphics card; there is
  nothing for you to install.
- One projector is one window on one display. How many projectors a computer can drive is how
  many displays its graphics outputs can run at once: each projector needs a display output (or
  a splitter that the computer sees as separate displays).

## How fast a computer it needs

Nothing has been measured yet on a reference machine for one projector, or for two projectors
and a camera, so this page does not give a number. What lumap tells you while it runs:

- the status bar shows the frame rate and turns red under 20 frames a second and amber under
  30, and says *The computer is busy: playing at N fps* when it falls behind;
- the go-live check warns that *The computer is busy* and names the heaviest
  content;
- a scan refuses to start when lumap draws too slowly to time its stripes.

Close other heavy apps for a show, and plug a laptop in. See
[The show stutters](troubleshooting.md#the-show-stutters).

## Camera (optional)

lumap maps by hand without a camera. A camera adds room scans, the drift check, recordings,
presence and gestures.

- Any camera Windows lists as a camera works: a USB webcam, or a phone or action camera that
  shows up as a camera (through its own app or a virtual camera). lumap opens it through ffmpeg.
- A phone as a camera must stay unlocked with its camera app open, plugged in and cool, and on
  the same network as the computer when it streams over Wi-Fi. See
  [A phone camera stops](troubleshooting.md#a-phone-camera-stops-freezes-or-shows-black).
- Recording takes the camera's picture up to 1920x1080.

## Network (optional)

- The phone remote needs the phone and the computer on the same network, and Windows Firewall
  allowing lumap to accept connections (on private networks only; **My phone can't open it** under the QR code checks and offers to add the rule). lumap serves it on port 8080 by default
  (`--remote-port`).
- OSC listens on port 9000 by default (`--osc-port`); messages from another computer need the
  firewall to allow them.
- lumap needs no internet connection. Optional online features are off unless you use them:
  update checks (turn off in **Settings**), the weather widget (*Allow internet fetch (opt-in)*
  ticked, querying Open-Meteo), the Claude Co-Pilot (requires your own Anthropic API key), and
  optional smart-home webhooks you configure yourself. See [Ambient](../ambient/room-switch.md).

## Disk

- Recording the show: a recording does not start with less than 500 MB free, warns under 2 GB
  and stops itself before the disk is full. See [Record the show](../perform/recording.md).
- A show is one small text file beside its media; films and pictures take what they take.

## What the installer brings

- lumap itself, the user guides (`docs` folder), licence files (`LICENSE.md`, `NOTICE.md`,
  `THIRD-PARTY-LICENCES.txt`), and the Unity and Godot game starter packs (`examples` folder).
- **ffmpeg** (with ffprobe and ffplay) in an `ffmpeg` folder beside `lumap.exe`: video, songs,
  the camera and recording all need it. lumap finds it there by itself.
- Optional bundled helpers when built into the release: the hand-tracking models (`models/`),
  Python runtime for the assistant (`python/`), and Spout2 support on Windows.
- Not included: projector drivers, a Spout sender (the game or app you show brings its own),
  Kinect SDK/drivers, or DS4Windows for PlayStation controllers.

## Not supported yet

From the platform table ([Platforms](platforms.md)), these are planned and not ready:

- macOS: an installer, Syphon input, starting with the computer, the file association, the
  `lumap` command on the PATH, in-app updates, device status, now playing and the notifications
  banner.
- Linux: an installer, starting with the computer, the file association, the `lumap` command on
  the PATH, in-app updates, holding the displays on, device status, now playing and the
  notifications banner.
- Spout is Windows only. **Syphon** is the same thing on a Mac; lumap does not have it yet.
