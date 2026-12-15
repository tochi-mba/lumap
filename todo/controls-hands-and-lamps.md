---
id: controls-hands-and-lamps
title: Controllers, lamps and MIDI in plain words: no addresses, one name for off, and a test fire that puts the room back
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/controller_menu.rs, crates/lumap-app/src/editor/panels/steps/control_menus.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs, crates/lumap-app/src/editor/panels/steps/lamp_menu.rs, crates/lumap-app/src/editor/panels/steps/pad_card.rs, crates/lumap-app/src/editor/panels/steps/pad_more.rs, crates/lumap-app/src/editor/panels/steps/gamepad_ui.rs, crates/lumap-app/src/editor/panels/steps/haptic_studio.rs, crates/lumap-app/src/editor/panels/steps/midi.rs, crates/lumap-app/src/editor/panels/steps/watch.rs, crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/rules.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
`midi-map-by-touching` changes how a control is learned, and `first-automation-in-three-clicks` the rules
card (rules_ui.rs, rule_menu.rs, rules_actions.rs); this is the rest.

| Where | Now | Should be |
| --- | --- | --- |
| state/control.rs:409,435 | "move a control to map it to /surface/logo/opacity", "forgot the control for /show/master" | "Move a slider or press a button on your controller: it will dim Logo", "Master is no longer on a controller. Undo brings it back". One function from address to words, used by all |
| state/rules.rs:242; rules_ui.rs:300, rule_menu.rs:9, control_menus.rs:23 | "Try it", "Try this rule now", "Test fire this zone" do the real thing: black, next cue, lamps. Nothing puts it back, and `test_rule` does not look whether a show is running | Before: hover says "Turns the lamp red and goes to the next cue, for real". In show mode refuse with the reason. After: "Put it back" for 10 seconds (the values before) |
| lamp_ui.rs:431, lamp_menu.rs:12,71, controller_menu.rs:30 | "LED Off", "Extinguish", "Lamp Off" | "Lamp off" everywhere; pressed again: "Lamp on", back to the colour it had |
| lamp_ui.rs:474,535 | "Granular motor, speed & lightbar lab", "Fire custom" | "Fine tuning", "Feel it" |
| gamepad_ui.rs:307 | "HID" and stick numbers on the main card | Under Details |
| controllers.rs:373 | Frameless roles | `choice` |
| controllers.rs:540 | "Feedback host:port" | "Send changes to (address:port)", with one line: "For a desk with motor faders" |
| midi.rs:209 | "Open MIDI port" with "None" chosen | Greyed: "Plug a controller in, then look again" |
| watch.rs:113-130 | "Camera learn", "Target", "Address", a list of addresses | "Do something when somebody moves here": the same plain list as for MIDI; the address under Details |
| watch.rs:200-262 | Picture with zones: a frozen camera keeps its last frame and looks live | Dim it and say how old it is, and the zone meters show a dash (bus.rs:491 already knows "frozen") |
| pad_card.rs:119, pad_more.rs:187 | Own copies of the short-name helper | The shared one |

Done when: no text on these cards starts with "/" outside Details (test over the accesskit tree), and a test
fires a zone, presses "Put it back", and finds the show's values as before.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
