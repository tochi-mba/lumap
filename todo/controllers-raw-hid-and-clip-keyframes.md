---
id: controllers-raw-hid-and-clip-keyframes
title: Read raw Sony HID input, rumble a lone DualSense, and edit haptic clip keyframes
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/live_input/gamepad/helper.rs, crates/lumap-sources/src/live_input/gamepad/dualsense.rs, crates/lumap-app/src/editor/panels/steps/haptic_studio.rs]
depends: []
added: 2026-12-14
---
Follow-up to overhaul-p6-multicontroller-roles-haptics (several controllers with roles, DSU demux, DualSense light bar, HapticClip). Left over: (1) the Windows helper only WRITES to the one Sony HID handle; read its input reports too (ReadFile on a thread) and feed dualsense::decode_input / decode_ds4_battery, so a DualSense or DS4 without DS4Windows shows sticks, buttons and battery as its own controller card; (2) rumble a DualSense with no XInput twin through dualsense::encode_output (motors are in the same report as the light bar: the hub must keep both and resend on change); (3) more than one Sony HID handle, so each pad's light bar can be set on its own (today the hub holds one light link, the room pad's); (4) the haptic clip studio only offers presets with rate and duty: let the user add, drag and delete keyframes on the waveform and save clips with the show. Done looks like: unit tests over recorded HID input reports, a UI test that adds a keyframe, and a rig check with two Sony pads and no DS4Windows.
