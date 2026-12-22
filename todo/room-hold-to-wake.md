---
id: room-hold-to-wake
title: New room effect: Hold to wake, a ring that breathes until a still hand opens it
status: blocked
priority: 3
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-core/src/project/camera.rs]
depends: []
added: 2026-12-22
---
Split out of `room-slow-magic` on 2026-12-22. A ring of light breathes slowly as an invitation. A hand held still for 2 s opens it. It was moving already, so nobody sees the moment when a late camera caught up.

**Blocked on one decision: what does it open?** The plan does not say. The plainest answer is that it brings the wall out of the dark, as waking from night does today (`wake_from_sleep` in `crates/lumap-session/src/state/ambient_night.rs`). If so, say too what it does when the wall is not dark.

**It asks people to put a hand in the light: never written first.** Built, tested and read by a second agent before it lands. The light is a ring round the place, never on the hand; the hand's place stays dark while a hand is in it and for as long as the camera is late after. The picture on the wall must never ask anybody to look into the projector.

Tile: "Hold to wake" (a ring that breathes). Setting: *Hold for* (1 to 4 s, 2 to start with), with a parameter address. The hold time and the ring are the ones other holds on the wall use; do not make a second set. Show at once what lumap knows at once (the ring closing, a sound); bring what the camera knows later. No camera: the ring breathes and wanders, and the panel says "With a camera this answers to people". The Simulated Wall's pointer held still opens it.

Done: a hand held for the set time opens it once with the pictures 2 s late; a hand that passes, or one the camera loses half way, does not; nothing changes by more than a tenth in a tenth of a second.

The same for every room effect (the tile, Undo, the palette, `RoomTuning`, the fade before the border, frame time under 8 ms, the contact sheet, `room_stage::Run` in every `Scene`) is listed in `room-slow-magic`; it holds here too.

## Docs & ADRs to update

- `docs/design/room-effects.md`: a paragraph, in plain words.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1, once a person can reach it.
- `docs/terms.json` if the name is a new word.
- A card in `tryout/` for the check on the wall with a late camera.
- ADR: none expected.
