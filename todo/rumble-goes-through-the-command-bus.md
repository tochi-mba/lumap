---
id: rumble-goes-through-the-command-bus
title: Controller rumble from rules goes through the command bus
status: open
priority: 3
area: game
files: [crates/lumap-session/src/state/quiet.rs]
depends: []
added: 2026-12-22
---
Left by the week-long room work of 2026-12-22: rumble asked for by a rule still skips the bus, so quiet hours and the log do not see it the same way as every other command. Route it through /game/rumble. Also from there, wanted and on no list: pixel drift for a picture left up for days, and one shared PowerShell helper in place of several.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- A rule's rumble: `RuleAction::Rumble { spec }` in `crates/lumap-session/src/state/control_room_ext.rs` (about line 413) calls the pads directly. The pads' side is `trigger_rumble` and `trigger_pad_rumble` (`state/pads.rs`, `state/lamps.rs`, `state/room_games.rs`).
- The bus: `crates/lumap-session/src/state/command_bus.rs` (992 lines: at the file-length limit, so new code goes in a module beside it). `/game/rumble` is listed in `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`.
- Quiet hours: `crates/lumap-session/src/state/quiet.rs` (no mention of rumble found by grep), `crates/lumap-core/src/quiet.rs`.

## Done looks like

- A rule that asks for rumble sends the same command `/game/rumble` sends, so the bus decides. A test fires a rule with a rumble action during quiet hours and finds it held and counted like any other held command, and outside quiet hours finds it in the log and at the fake pad once.
- Rumble from games (`player_rumble`) is left as it is unless the same hole is found there; say what was found.

## UI/UX

Small but seen: in quiet hours a rule no longer buzzes a controller on the bedside table; the line that says what the quiet is holding counts it. No new control or words. Nothing changes on the projector. Guide: `docs/ambient/automations.md` only if it lists what quiet hours hold. CHANGELOG under Fixed.

## Not this task

The last sentence names two other wishes (pixel drift for a picture left up for days; one shared PowerShell helper). They are separate work with other files. Whoever takes this adds each as its own task and removes the sentence.

## Docs & ADRs to update

- none unless the behaviour a person sees changes.
