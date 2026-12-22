---
id: remote-walk-the-room-loses-the-dead-chips
title: The room-part chips in *Walk the Room*, which change nothing, are gone
status: open
priority: 3
area: remote
files: [crates/lumap-control/assets/remote-room-walk.js, crates/lumap-session/src/state/phones.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The phone's *Walk the Room* shows a row of chips for the part of the room (`remote-room-walk.js`). The choice is stored by `state/phones.rs`; only a test reads it (`surface_zone_tag`).

**What a person meets.** They tap where they stand, the chip lights up, and nothing else happens.

**Done looks like.** Remove now. No to-do asks for it back, so nothing replaces it. The chips, the tag they send and what `state/phones.rs` stores of it go. Naming walls, the light and the speakers stay. A test in `tests/remote/room-walk.test.mjs` opens the first step and finds no `walk-zone-` chip and no button with one of their names, and saves a wall's name as before; a Rust test sends an old phone's request that still carries the tag and it is taken without an error. A file that still holds the old value opens with no error and no warning, and the value is ignored.

**UI/UX.** On the phone the row of chips is gone; the step goes from the name straight to *Save wall name*, and nothing else moves. The guide (*Walk the Room*) never named the chips: check that it still does not. The computer and the wall do not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`, the card phone-sketchpad-camera-palette-and-walk.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
