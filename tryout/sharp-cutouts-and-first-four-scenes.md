---
id: sharp-cutouts-and-first-four-scenes
title: Projector-resolution cutout masks, first four scenes, and off-loop playback
status: untested
priority: 1
area: library
gear: [projector]
session: dark-room-projector
todos: [cut-outs-sharp-as-the-projector, scenes-drawn-first-four, content-drawn-off-the-frame-loop]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the physical projector in a darkened room and map a crisp cutout shape or feathered mask onto a real architectural feature.
- Have a heavy video clip or slow-loading source ready alongside the built-in generative scenes.

## Steps to try

1. Apply a fine feathered cutout mask (`Soft edge`) on a mapped surface and examine the projected edge up close on the wall.
2. Preview the first four generative scenes (**Rainbow**, **Sparks**, **Lava**, **Stardust**) on the projector at full brightness and medium dimness.
3. Trigger a slow or stalling media decode on one surface while a generative scene runs on a second surface.
4. Watch frame pacing and UI responsiveness while switching scenes and scrubbing.

## What good looks like

- Cutout edges stay razor-sharp at native projector resolution with smooth, stair-step-free feathering on the real wall.
- **Rainbow**, **Sparks**, **Lava**, and **Stardust** render vivid, seamless motion without clipped black bands or frozen frames.
- Source decoding stays off the main frame loop: a slow decode shows a cached/blank frame gracefully without stuttering the UI or other surfaces.

## Edge cases to poke

- Enable **Mix in linear light** on the projector output and inspect soft-edge overlaps between two scenes.
- Load an oversized or corrupted media file on one surface while another scene plays and confirm the frame loop stays smooth.
- Toggle **Warmth** (`1800-6500 K`) and **Soft edge** (`0-40 %`) on Kelvin solids alongside a cutout mask.
