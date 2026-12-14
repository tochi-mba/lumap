---
id: controller-motion-shake-trigger
title: Read the pad's gyro and accelerometer: a shake trigger for rules and games
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/live_input/gamepad/protocol.rs, crates/lumap-sources/src/live_input/gamepad/mod.rs, crates/lumap-core/src/rules/mod.rs]
depends: [controllers-raw-hid-and-clip-keyframes]
added: 2026-12-14
---
GamepadState carries sticks, triggers, buttons, touch and battery, no motion. The DSU / Cemuhook packets (the Ds4Udp source) already carry accelerometer and gyro, and so do raw Sony HID reports; XInput has none, so say so on the card when the pad is XInput only. Add accel and gyro to GamepadState, a pure shake detector (acceleration magnitude swinging past a threshold three times in 0.6 s, with a refractory second), a RuleTrigger::GamepadShake, and tilt as a game input (tilt to steer the paddle or cursor). Done: detector tests on recorded-looking samples, a parse test for the DSU motion fields, a rule test.
