---
id: phone-sketchpad-camera-palette-and-walk
title: Phone Wall Sketchpad, Laser Ink, Camera Palette Sampler, and Walk the Room
status: untested
priority: 2
area: remote
gear: [phone, projector]
session: phone-remote-sofa
todos: [phone-wall-sketchpad-and-laser-ink, phone-camera-palette-sampler, phone-room-calibration-and-sound-walk]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the projector to the room and open the HTTPS Phone Remote on a phone with a working camera.
- Have a colorful object (book cover, pillow, or mug) nearby to sample.

## Steps to try

1. Open **Wall Sketchpad** on the phone, pick a surface, and draw strokes directly on the aspect-matched canvas; watch lines appear live on the projected surface.
2. Enable **Laser Ink** (4-second fade) and draw quick circles/arrows; then draw a keeper doodle and press **Keep Sketch**.
3. Open **Match object** (Camera Palette Sampler) on the phone, point the phone camera at the colorful object, sample its palette, and push the colour onto the room.
4. Launch the 3-step **Walk the Room** calibration tour on the phone: rename a wall nickname, check ambient light sensor/presets, and step through the speaker check.

## What good looks like

- Sketchpad aspect ratio matches the chosen wall plane so circles drawn on the phone look circular on the wall.
- **Laser Ink** fades cleanly after ~4 seconds while **Keep Sketch** persists cleanly as a wall piece.
- Palette Sampler extracts dominant accurate hues and applies them without blinding white flashes.

## Edge cases to poke

- Rotate the phone landscape vs. portrait while sketching and verify stroke coordinates do not skew.
- Cancel **Walk the Room** halfway through and confirm partial wall renames or light presets remain clean.
- Test Camera Palette Sampler over plain HTTP vs. HTTPS and verify clear guidance if camera access is blocked on HTTP.
