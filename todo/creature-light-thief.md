---
id: creature-light-thief
title: New creature: Light Thief, it steals the 4 out of the clock on your wall
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/ambient_post.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: A small quick creature reaches into the clock on your wall, pulls out the 4, and runs off
along the shelf with it.

The moment: The clock really has a hole in it. The thief puts the digit back twenty seconds later,
crooked, looks at it, and straightens it.

How it works: A low, long-armed shape about 90 pixels tall with one striped tail, drawn like Mote
from blended shapes. It picks something small and bright from another piece on the wall: a digit,
a star, a petal, a tile. That cell is taken out of the piece's own picture, so whatever lies
behind shows through, and the same pixels travel in its arms. It climbs, leaps and hides behind
cover like anyone else, stashes the thing behind the door, and always brings it back. It works at
night, more often when nobody has moved for a while, and freezes with the loot above its head if
somebody walks in. In the middle of a loud song it steals on the bar. With no scan it runs along
the top of the surface next to its victim. With nothing to steal it sulks at the end of the ledge.
If the *Lamplighter* is up, it takes one of his lamps and he walks over to get it back.

Settings: How often, 0 to 12 times an hour (3). Keeps it for, 5 to 60 seconds (20). May steal
from, a list of pieces (clocks and looks; never notifications, timers, the breath pacer or the
to-do list).

Built from: `crates/lumap-sources/src/ambient_post.rs` (where a piece's frame is already changed
after drawing), `crates/lumap-sources/src/source_set.rs`,
`crates/lumap-sources/src/timepiece/mod.rs` (where a digit is), each surface's warp to carry the
cell onto the wall, roads and cover.

Hard part: the hole and the stolen copy must be the same pixels at the same moment. Take both from
one frame, and keep the hole open in the clock even when the minute changes, so the clock shows
the new time with a digit missing.

Walking away: right from everywhere.

Done when: a test takes a cell, checks the hole is clear and the copy is identical, and that after
the set time the frame equals the untouched one; the clock is whole at least 95 percent of any
hour.

Size: large. Wow: 5.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-sources/src/ambient_post.rs`
(`post_process`, where a piece's frame is changed after drawing),
`crates/lumap-sources/src/source_set.rs`, `crates/lumap-sources/src/timepiece/mod.rs` and
`crates/lumap-session/src/room.rs` exist.

Tile: **Light Thief**. Picture: a small long-armed creature running along a shelf with a
glowing "4" over its head, and a clock behind it with a gap.

Added to "Done when": the hole-and-copy test goes through the real frame path (a clock
source polled, then post-processed), not on hand-made frames. Tests for: nothing to steal
(it sulks, draws no hole); the victim is removed from the wall while its digit is out (the
digit is dropped, nothing is left floating); a cue changes the clock mid-theft; the
minute changes while the digit is out. A test that it never touches the pieces on the
never list (notifications, timers, the breath pacer, the to-do list), by kind, so a new
piece is safe by default: the list is "may steal from", not "may not".

UI/UX, its own:
- A clock with a digit missing looks broken to somebody who does not know. So: the theft
  is never longer than the set time, the clock is whole at least 95 % of any hour (as
  above), and the clock's own card says while it happens: "The Light Thief has the 4. Back
  in 12 s."
- Settings words: *How often* (never to 12 times an hour), *Keeps it for* (5 to 60 s),
  *May steal from* (a list of the pieces on the wall with a tick each; clocks and looks
  are ticked at first).
- A person who needs the time now: clicking the clock, or any timer or alarm going off,
  makes it give the thing back at once.
- Never during a show unless a cue asks, never from a piece a cue is holding.

Split when taken: 1. take a cell out of a piece and carry the same pixels, with the hole
test and the never list; 2. the creature: picks, climbs, hides, brings back (needs
`creatures-one-mind-roads-and-cover`); 3. night habits, the freeze, music, the
Lamplighter's lamp.

Shared by every creature (see also `creatures-one-mind-roads-and-cover`):
- Where a person finds it: Design, **Library**, filter *Creatures & 3D*
  (`crates/lumap-app/src/editor/panels/steps/content_features.rs`), and the *Creatures*
  card under *Wall Residents* in the Interactive workspace
  (`panels/steps/residents.rs`, which today offers *Add Mote Pet* and *Add 3D illusion*).
  Ctrl+K finds it by name.
- Starts with one click on the tile and looks right with no setting touched. Its settings
  are on its card, each slider with a name a screen reader hears and plain words at both
  ends; numbers are in the hover text for an expert, and each live value gets a parameter
  address so OSC, MIDI, cues and undo work.
- Removing it is one undo. Its settings are kept with the show.
- No scan, no camera, no music, no controller: each case is named in "How it works" above
  and must be a test, and the card says in one quiet line what would add to it ("Scan the
  room and it will walk your real shelves") with the button that does it. It never shows an
  error for a thing that is merely missing.
- In a show: it does only what the cue says, never puts a card, a hint or a camera picture
  on the projector, and Blackout hides it. At night it follows the room's night hours.
- Safety on a bedroom wall: no more than 3 flashes a second measured on the drawn frames
  (as `crates/lumap-sources/src/generator/flash_tests.rs` does), no full white, most of the
  wall stays dark, and nothing bright is drawn at the height of a pillow more than
  elsewhere.
- Frame time: 8 ms a frame for everything on the wall is the target; one creature may take
  at most 2 ms of it at the projector's size. Measured by timing every drawn frame as
  `crates/lumap-session/examples/room_fx_sheets.rs` does, and read from the status line's
  cost readout on the show laptop; both numbers go in the pull request.
- "People laugh", "a stranger can say" and "still pleasant on the tenth evening" are for a
  person in the room: a try-out card in `tryout/`, never a claim by an agent. Stills are
  looked at by somebody who did not write it.
- `crates/lumap-session/src/room.rs` is at 998 lines of the 1000 allowed and
  `crates/lumap-core/src/pet.rs` at 898: new code goes in new files.
- Docs: `docs/design/creatures-and-illusions.md`, `docs/design/library.md`; CHANGELOG.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-light-thief.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
