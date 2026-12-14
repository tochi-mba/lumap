---
id: sony-hid-rig-check-and-saved-clip-osc
title: Rig-check direct Sony HID pads, and play saved haptic clips by name over OSC
status: open
priority: 3
area: game
files: []
depends: []
added: 2026-12-14
---
Follow-up to controllers-raw-hid-and-clip-keyframes. (1) The helper now holds up to four Sony HID handles, reads each one's input on a thread (S lines) and writes reports lumap builds (sony.rs HidPads). Not yet proven on hardware: check with two Sony pads (one DualSense, one DS4; USB and Bluetooth) and no DS4Windows that each gets its own card with sticks, buttons and battery, rumbles on its own (Identify), and takes its own light bar (room lamp pad). Check that a Bluetooth pad switches to full reports after the calibration feature read, and that a pad DS4Windows also exposes is not listed twice. (2) Clips saved with the show (game.haptic_clips) play from the studio, but /game/rumble clip:<name> in state/game.rs only looks up presets: make it try GameConfig::saved_clip first. (3) state/pads.rs module doc still says the hub holds one Sony light link.

Note (2026-12-14, todos-batch-10): The helper's embedded C# was compiled with Add-Type under Windows PowerShell 5.1 on 2026-12-14 and compiles. Reading a real pad, rumble, the Bluetooth feature report and the tilt direction are still unproven.
