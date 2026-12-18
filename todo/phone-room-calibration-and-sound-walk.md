---
id: phone-room-calibration-and-sound-walk
title: Walk-the-room Phone Remote wizard for nicknames, room light, and speaker knock calibration
status: open
priority: 3
area: control
files: [crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets, crates/lumap-session/src/state/control.rs, tests/remote/room-mode.test.mjs]
depends: [phone-gyro-pointer-and-touchpad, sound-knock-where-are-your-speakers]
added: 2026-12-18
---
Setting up surface nicknames (`bed wall`, `desk`, `door`), SafeMap room brightness, and stereo/surround speaker placement normally means walking back and forth between the desk PC and the rest of the room. A guided 3-step **"Walk the Room"** setup mode on the Phone Remote lets someone walk around their actual room once with their phone and finish all three steps comfortably.

**What:**
1. **Step 1 -- Point & Name Walls:** Aim the phone pointer (or tap each surface tile on the mini map) to set plain-English nicknames (`desk`, `bed wall`, `kitchen counter`) and optional room zones without typing at the PC.
2. **Step 2 -- Sample Room Light for SafeMap:** Read `AmbientLightSensor` where supported -- or offer three clear visual presets (`Pitch Dark`, `Cozy Lamp`, `Bright Daylight`) -- to tune SafeMap legibility and Evening Wind-Down ceiling automatically.
3. **Step 3 -- Sit & Point Speaker Knock Calibration:** Stand or sit in the main listening spot (sofa/desk/bed), tap **"Knock next speaker"**, and aim the phone toward where each knock actually comes from to save accurate `room_sound::Layout` speaker angles.

**Files:** `lumap-control` web routes/assets, `lumap-session` control state, and `tests/remote/`.
