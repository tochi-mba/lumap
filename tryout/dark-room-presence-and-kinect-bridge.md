---
id: dark-room-presence-and-kinect-bridge
title: Dark-room presence, multi-hand/touch Vision OSC, and Kinect depth bridge
status: untested
priority: 2
area: scan
gear: [webcam, kinect, projector]
session: camera-and-scan
todos: [vision-osc-multi-hand-touch-and-viewer, kinect-dark-room-bridge, external-depth-and-body-input]
added: 2026-12-18
last_tested: ""
---

## Setup

- Darken the room with the projector on, a webcam watching the wall/play space, and optionally a Kinect v1 or v2 connected through `lumap-kinect-bridge` on Windows.
- Open an OSC monitor (or lumap's OSC/Diagnostic view) to observe `/lumap/hand/*`, `/lumap/stage/touch/*`, `/lumap/stage/viewer/0`, and `/lumap/stage/body/*`.

## Steps to try

1. Stand in the darkened room with only projector light on the wall and check **Presence** (*I see someone*) plus hand tracking at normal and low light.
2. Place two hands in view (or two people side by side) and verify multi-hand `/lumap/hand/<n>` and touch `/lumap/stage/touch/<id>` events update cleanly.
3. Launch `lumap-kinect-bridge` with a Kinect v1/v2 attached (or external depth/body OSC feed) and verify depth + skeleton joints stream to `/lumap/stage/body/<id>/joint/<idx>` and `/lumap/stage/viewer/0`.
4. Confirm `room.toml` keeps unified structural room geometry consistent across camera and depth inputs.

## What good looks like

- Standing still or sitting down in the beam does not falsely trigger a projector-moved alert or lock out Presence.
- Multi-hand and viewer coordinates match physical wall/stage positions smoothly without jumping to palm-box corners.
- When the depth bridge stops or disconnects, lumap falls back to webcam/vision gracefully within ~1.5 seconds without freezing hands or brushes.

## Edge cases to poke

- Wave an open palm (hush/blackout gesture), then freeze or cover the camera and verify held states release after ~1.5 seconds.
- Disconnect and reconnect `lumap-kinect-bridge` mid-session to confirm automatic reconnection without stale skeleton ghosts.
- Test with two people crossing paths in front of the wall to inspect ID stability and touch cleanup on exit.
