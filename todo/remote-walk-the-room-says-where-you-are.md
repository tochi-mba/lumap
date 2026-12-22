---
id: remote-walk-the-room-says-where-you-are
title: The room part picked in *Walk the Room* is used, or its chips go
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

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Wired: name what it is for before building, for example that the surfaces of that part come first in the phone's list. A test taps the chip in `tests/remote/room-walk.test.mjs`, and a Rust test follows it to what changes.

**UI/UX.** If it stays, one line above the chips says what a tap does. Chips say whether they are on (`aria-pressed`, as today). No phone sees where another one is unless its owner chose to say so. The wall shows nothing of who is where.

**Owner decision.** D12: a phone is not a person; do not count it as one.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`, the card phone-sketchpad-camera-palette-and-walk.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
