---
id: creature-shove-up
title: New creature: Shove Up, round birds on a shelf with no room for the last one
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/bands.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: A row of round little birds sits on your real shelf, and there is never quite room for the
last one.

The moment: One squeezes in, the push travels down the row bird by bird, and the one at the far
end falls off, flaps, and comes back to squeeze in at the other end.

How it works: Five to nine round bodies, 50 to 80 pixels, each with a dot eye, a beak, two thick
legs and its own width. It is a simple one-line crowd: each keeps a gap, and a shove passes on
with a small delay. Each bird owns a slice of the sound, fat low ones on the left and small high
ones on the right, and opens its beak when its slice is loud, so the row sings the song. Music
from other apps has only a loudness, so then they sing together. A person coming near turns every
head at once; a hand, or the controller's trigger, sends them up, round, and down on the next
ledge. At dusk they tuck in their heads; at dawn one wakes and wakes the others. If Mote or the
one from behind the switch walks along that shelf, they have to shuffle to let it by. With no
ledge they sit along the top of the surface.

Settings: Birds, 3 to 12 (7). Temper, 0 to 1 (0.5). Sings with the music, 0 to 1 (0.7). Shelf, a
ledge (the longest level one).

Built from: level rails in `room_fields/anchors.rs`, the perching and scattering in
`room_fx/fireflies.rs`, `crates/lumap-sources/src/bands.rs` (sixteen bands, which would have to be
passed to room sources), `away_from_people`.

Hard part: comic timing. A shove that moves everyone at once is just sliding. Pass it on at 80 to
120 ms a bird, with the last one teetering for half a second.

Walking away: feet on a real ledge, right from everywhere.

Done when: a test with one bird too many always has exactly one fall and the count never changes;
people laugh without being told what to watch.

Size: medium. Wow: 4.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-sources/src/bands.rs` (the sixteen bands;
passing them to room sources is new, as the text says) and
`crates/lumap-session/src/room.rs` exist; level rails are in
`crates/lumap-vision/src/room_fields/anchors.rs`; perching is in
`crates/lumap-vision/src/room_fx/fireflies.rs`; `away_from_people` is in
`room_fx/waterfall.rs`.

Tile: **Shove Up**. Picture: seven round birds squeezed on a shelf edge, the last one
tipping off the end.

Added to "Done when": the count test runs for an hour of simulated time with music, a
person coming near and a scatter in it, and the number of birds never changes; a test that
a shove passes at 80 to 120 ms a bird (the comic timing is a number, so test it); a test
with no ledge (they sit along the top of the surface) and with music from another program
(they sing together); a test that passing bands to room sources costs nothing when no
creature asks for them. "People laugh" is a try-out card.

UI/UX, its own:
- Settings words: *Birds* (3 to 12), *Calm to pushy*, *Sings with the music* (not at all
  to a lot), *Shelf* (pick a ledge by clicking it on the canvas; the longest level one at
  first).
- The shelf chosen is drawn as a line on the canvas while the card is open, so the person
  sees where they will sit.
- Scatter by hand or trigger: at most once every few seconds, so a child holding the
  trigger does not make a strobe of wings.
- Beaks opening with the music are small; they must not read as flicker: under 3 a second
  for each bird at any tempo (hold a beak open through fast notes).

Size: medium, one change. It does not depend on `creatures-one-mind-roads-and-cover` in
the front matter, but a row of birds on two projectors must still be one row: test it or
add the dependency.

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
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-shove-up.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
