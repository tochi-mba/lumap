---
id: kinect-bridge-says-why-it-stopped
title: Kinect bridge: why it stopped is said in words, and it stops retrying
status: open
priority: 3
area: camera
files: [crates/lumap-sources/src/live_input/os.rs, crates/lumap-vision/src/depth_input.rs, tools/lumap-kinect-bridge/Program.cs]
depends: [kinect-decide-wire-or-say-not-yet]
added: 2026-12-22
---
Audit 2026-12-22. The bridge's stderr goes to null and the user would get 'Kinect bridge stopped (exit code: 2)' (os.rs 416-417, 513); it relaunches every 3 s for ever; neither status string is shown anywhere. With the v2 SDK installed the bridge picks v2 over an attached v1 (KinectV2Backend.cs 36-37); Azure Kinect is unknown; an unknown sensor byte or protocol version is dropped with no log (depth_input.rs 75, 792). Bridge hands go out as stage coordinates with no calibration and their index shifts with the webcam's hands (live_camera_osc.rs 450-457); the touch plane is a fixed 2.2 m (Program.cs 19). Done: stderr's last line is kept and shown with what to do, retries back off and stop after five, a wrong version or unknown sensor is named in the camera card, hands from the bridge keep their own index and go through the scan's calibration.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
