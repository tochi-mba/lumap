---
id: room-leans-to-people
title: The room leans to you: what is on the wall is brighter on the side where people are
status: open
priority: 3
area: looks
files: [crates/lumap-session/src/vision.rs, crates/lumap-session/src/room/signals.rs]
depends: []
added: 2026-12-22
---
Split out of `room-slow-magic` on 2026-12-22. From the plan's "Slow magic": whatever is on the wall brightens by a quarter on the side where people are, over 4 s.

**This is light on the side where people stand: never written first.** Built, tested and read by a second agent before it lands. "Brighter" must not mean "more light on them": the safe reading is that the other side goes down by the share chosen and nobody's side ever goes above what the show asked for.

It is not a tile: it changes whatever else is on the wall, so it is a switch, *Lean towards people*, on the room's settings, with *How much* (0 to 0.5, 0.25 to start with) and a parameter address each. Off in every show that does not say otherwise.

What is there today: nothing says on which side people are. `Seen::presence` in `crates/lumap-session/src/vision.rs` has the centre of movement, in the camera's picture and only while room presence asks; `Seen::shadows` has where people stand in the light, which a scan carries to the wall (`room/shadows.rs`). `LiveSignals` has nothing about people.

Done: a pure follower (where people are, how sure, the last side) that takes 4 s from one side to the other whatever the camera sends, tested with a place that jumps every frame and with a camera that stops (it goes back to level over 4 s); the switch reaches the wall through the renderer and its reference together (`gpu_matches_software_oracle`); Blackout, the master and beam dimming come after it and win; no place gets brighter than without it. No camera: nothing leans, and the switch says it needs one.

The same for every room effect (the tile, Undo, the palette, `RoomTuning`, the fade before the border, frame time under 8 ms, the contact sheet, `room_stage::Run` in every `Scene`) is listed in `room-slow-magic`; it holds here too.

## Docs & ADRs to update

- `docs/design/room-effects.md`: a paragraph, in plain words.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1, once a person can reach it.
- `docs/terms.json` if the name is a new word.
- A card in `tryout/` for the check on the wall with a late camera.
- ADR: none expected.
