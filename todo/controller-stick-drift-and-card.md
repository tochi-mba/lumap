---
id: controller-stick-drift-and-card
title: A drifting stick is centred, not lit: rest calibration, and the controller card honours the deadzone
status: open
priority: 1
area: game
files: [crates/lumap-app/src/editor/panels/steps/gamepad_ui.rs, crates/lumap-sources/src/live_input/gamepad/protocol.rs, crates/lumap-session/src/state/game.rs, crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-14
---
Seen on the rig (2026-12-14, DualShock 4 through DS4Windows XInput): the left stick rests at LY +0.14 to +0.15 and its ring on the controller card is always lit. Three things. (1) gamepad_ui.rs lights a stick at abs > 0.05 (near line 736) and prints the raw values, ignoring game.stick_deadzone (default 15 %): light it and print it from the value after apply_deadzone, with the raw value small and muted beside it. (2) A rest of 0.15 sits exactly on the default deadzone, so it leaks. Add rest calibration: a 'Centre sticks' button (hands off for a second, the mean of each axis is stored per machine in the settings file, keyed by pad id, and subtracted before the deadzone, rescaled so full travel still reaches 1.0), and notice drift by itself: an axis that holds one non-zero value within 0.02 for 5 s with no button pressed gets a line 'Left stick drifts (rests at +0.15)' with the Centre sticks button beside it. (3) In the card's header the words 'Controller connected' are drawn under the source pill ('Xinput (DS4Windows)') at the narrow panel width: let the row wrap or shorten to the pill alone. Done: unit tests for the centred and rescaled value and the drift detector (pure functions), a UI test that a resting 0.15 does not light the stick after Centre sticks.
