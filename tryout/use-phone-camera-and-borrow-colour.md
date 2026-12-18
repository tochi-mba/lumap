---
id: use-phone-camera-and-borrow-colour
title: Use my phone as a camera, multi-camera trust/handoff, and Borrow a Colour
status: untested
priority: 1
area: camera
gear: [webcam, phone, projector]
session: camera-and-scan
todos: [use-my-phone-as-a-camera, light-borrow-a-colour, every-camera-earns-its-say]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the projector aimed at the room wall, plus a primary USB webcam and a smartphone (Android or iPhone) ready to join as a camera.
- Have a bright physical object or room accent light visible to the camera.

## Steps to try

1. In **Rig / Cameras**, select **Use my phone** and follow the Android or iPhone setup steps while the live arrival watcher waits for the phone stream.
2. Assign **Main** to the primary camera and **Backup** to the second camera; verify **Check now** / pre-scan camera visibility reports *Sees all of it*, *Sees part of it*, or *Does not see it*.
3. In Show mode, cover or unplug the Main camera and confirm the 1-second backup camera handoff takes over cleanly; then slightly nudge the Main camera and verify **Re-align** appears only for main-camera shifts.
4. In **Design / Light**, select **Borrow a Colour** to flood the room from a live camera sample (and test **Match object** from the phone camera) onto the projected surfaces.

## What good looks like

- Phone camera arrives automatically in the live arrival watcher without manual IP guesswork.
- A bumped backup camera does not falsely trigger **Re-align** for the main projector alignment, and unplugging the main camera hands off smoothly in ~1 second.
- **Borrow a Colour** spills rich, stable room hues without flickering wildly on camera auto-exposure noise.

## Edge cases to poke

- Stop the phone camera stream mid-show and check the frozen-webcam age overlay and clean fallback.
- Mark a second camera as *Looks at* people (presence only) and verify scans exclude it from projector-wall calibration.
- Test **Presence fine tuning** presets (*Less sensitive*, *Normal*, *More sensitive*) and watch the *I see someone* indicator.
