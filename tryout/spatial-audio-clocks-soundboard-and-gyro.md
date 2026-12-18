---
id: spatial-audio-clocks-soundboard-and-gyro
title: Surface-anchored audio, clock chimes, Spatial Soundboard, and gyro pointer sound
status: untested
priority: 2
area: audio
gear: [stereo-or-surround, phone]
session: audio-rig
todos: [sound-comes-from-where-it-is, phone-spatial-soundboard-minimap]
added: 2026-12-18
last_tested: ""
---

## Setup

- Have calibrated stereo or surround speakers connected and a phone paired on Phone Remote.
- Place two pieces on opposite sides of the room (for example, a Clock widget on the left wall and an Ambient piece on the right wall).

## Steps to try

1. Open **Piece audio & chimes** on the left-wall Clock / Pomodoro widget: test alternating tick/tock, minute detents, and hourly or quarter-hour strikes.
2. Move the Clock widget across the room from left to right and listen as the tick/chime panning follows its surface position; watch for the visual chime pulse on the wall.
3. Open **Spatial Soundboard** mini-map on the Phone Remote (`/api/soundboard/...`), inspect the Mono/Stereo/Surround honesty banner, and trigger positioned sound pads around the room.
4. Enable **Gyro pointer spatial audio** and sweep the phone pointer across surfaces using `Air shimmer`, `Laser hum`, `Glass harp`, and `Water ripple`.

## What good looks like

- Sounds pan smoothly toward the surface where the clock, pin, or soundboard pad lives, with zero abrupt jumps.
- Gyro pointer audio swells with pointer velocity, gives subtle edge detents when crossing surface borders, and drops silent cleanly when the pointer rests.
- **Quiet hours** and **Focus mode** silence chimes cleanly while optionally keeping visual chime pulses.

## Edge cases to poke

- Aim two phones at once with Gyro pointer audio enabled to hear multi-pad chord harmony without distortion or clipping.
- Test a custom audio loop (`Custom loop`) with a short WAV/OGG file and check seamless looping.
- Trigger a chime during active Companion TTS speech to verify non-clipping mix/ducking.
