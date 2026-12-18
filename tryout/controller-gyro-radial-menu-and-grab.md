---
id: controller-gyro-radial-menu-and-grab
title: Controller gyro pointer, Grab & snap, radial item menu, and interaction SFX
status: untested
priority: 2
area: controllers
gear: [controller, projector, stereo-or-surround]
session: party-multiplayer
todos: [point-with-the-controller, spatial-item-menu-and-radial-controls, spatial-interaction-sound-effects]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect a DualSense/DualShock (gyro-capable) and/or standard Xbox gamepad, plus projector and stereo/surround audio.
- Open **Design** or **Interactive** with movable wall items and Painting / Game Mode available.

## Steps to try

1. Enable **Point with the controller** (gyro pointer) and test **Reset center**; aim at wall items and test Painting with *Soft brush* vs. *Crisp pen*, plus zero-camera Game Mode (`/lumap/stage/pointer/<n>`).
2. Grab a wall piece using hand pinch dwell, controller gyro pointer, or universal stick/D-pad + `L1`/`R1`; move it across magnetic surface edges to feel hysteresis snapping and controller haptics.
3. Open the **Spatial Item Menu / Radial Controls** on a wall item: switch skins/animations, tweak values radially, and inspect controller button rebinds.
4. Listen to **Interaction sound effects** across different packs and test adding a custom SFX cue.

## What good looks like

- Gyro pointer aims cleanly after **Reset center** without jittering at rest; stick/D-pad fallback works smoothly on non-gyro Xbox controllers.
- Magnetic edge hysteresis holds items cleanly on surface borders without rapid flicker between adjacent surfaces, accompanied by crisp haptic/audio detents.
- Radial menus stay legible at wall viewing distance and close cleanly on confirm or cancel.

## Edge cases to poke

- Power off or unplug the controller mid-grab or mid-radial-menu and verify the grabbed piece snaps cleanly without locking or vanishing.
- Switch controller between USB cable and Bluetooth (or DS4Windows) and confirm no duplicate controller ghost takes a second seat.
- Test custom interaction SFX with a missing or invalid audio file path and check fallback behavior.
