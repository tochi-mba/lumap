---
id: creature-the-long-one
title: New creature: The Long One, its head comes out while its tail is still going in
status: open
priority: 1
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-vision/src/room_fx/nature.rs, crates/lumap-vision/src/paint/light.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

The first creature to build: it proves the roads, the cover and the single mind, and it is right
from every seat.

Pitch: One very long ribbon of a glowing animal threads itself through your room, in behind the
door, over the frame, across the front of the lamp, behind the wardrobe, so its head comes out
while its tail is still going in somewhere else.

The moment: You think three creatures are sliding along in three places. Then the head passes its
own tail and you see it is one. After a minute you notice the beat: each one starts at the head as
a bright band and runs down the body, so you can watch it go in behind the door and come out from
behind the lamp on time.

How it works: The body is the head's own past path: a point two metres back is where the head was
two metres ago. It is drawn as about sixty overlapping rounded plates, 40 to 70 projector pixels
wide and tapering, with a lantern rib every fourth plate, a blunt face, wide-set eyes and two long
whiskers: an original design, all maths. Trips alternate behind and in front of cover. In front,
the light lands on the real lamp or box, which is what makes it look near. Where the body crosses
itself the upper strand has a black rim, so you read over and under. It speeds up with the bar's
energy, curls toward a located controller, and stops at arm's length of a person's shadow, looks,
and goes round. After 23:00 it sleeps coiled round a door frame, breathing. With no scan it weaves
through the mapped surfaces' outlines. With no music a slow breath runs down it. With no people it
just travels.

Settings: Length, 1 to 4 frame widths (2). Speed, 0.02 to 0.3 frame widths a second (0.08). Beat
bands, 0 to 1 (0.5). Hides behind, a list of surfaces (all that stand off the wall).

Built from: roads and cover above; `crates/lumap-session/src/room.rs` (`Runtime`, `RoomSource`),
`crates/lumap-vision/src/room_fx/nature.rs` (`Drive`), `crates/lumap-vision/src/paint/light.rs`
for the glow, `room/signals.rs` for beats.

Hard part: the cut at a real object's edge. Three pixels out and it is a drawing of a worm. Use
surface outlines for cover, pull the light 2 to 3 pixels inside them, and let the body dim over
the last 20 pixels before it goes in.

Walking away: it lies on the surfaces and is really hidden by real things, so it is right from
everywhere.

Done when: a ten-minute simulated run keeps visible plus hidden length equal to the set length in
every frame and the head never moves further than speed times time; a render shows three loops of
one body; on the wall its cut at a lamp sits within 3 pixels of the lamp's edge.

Size: medium. Wow: 5.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `Runtime` (about line 681) and `RoomSource` (about 127)
in `crates/lumap-session/src/room.rs`; `crates/lumap-vision/src/room_fx/nature.rs`;
`crates/lumap-vision/src/paint/light.rs`; beats in `crates/lumap-session/src/room/
signals.rs`. `controller_pos` was not found by grep: find how a located controller's place
reaches a room source before promising "curls toward a located controller".

It is the first creature and proves `creatures-one-mind-roads-and-cover`, which must be in
first.

Tile: **The Long One**. Picture: one glowing ribbon passing behind a door frame and coming
out over a picture frame, its head near its own tail, on dark.

Added to "Done when": the ten-minute run is a test (length kept, head speed bounded) and
also checks that with two projectors there is one body with no gap or double at the seam.
A render at a fixed seed is looked at by somebody who did not write it. Tests for no scan
(it weaves through the surfaces' outlines), no music (the slow breath), no people. The cut
at the lamp within 3 pixels is a try-out card on the real wall.

UI/UX, its own:
- Settings words: *Length*, *Speed* (slow to quick), *Beat bands* (none to strong), *Hides
  behind* (a list of surfaces with a tick each; those that stand off the wall are ticked
  at first). Clicking a surface on the canvas ticks it too.
- With nothing to hide behind, the card says "It has nothing to go behind yet. Add a
  surface on something that stands out from the wall."
- Safety, its own: the beat band running down the body is a moving brightness, not a
  flash of the whole body; at 180 beats a minute it still passes the 3-a-second rule
  because it travels (test it on drawn frames). Its speed is capped so it never rushes at
  a person, and it stops at arm's length of a shadow.
- After 23:00 it sleeps, coiled and dim: say so on the card ("Asleep until morning") so
  nobody thinks it broke; *Wake it* brings it back for ten minutes.
- The Docs list below names `docs/design/screens.md`: that is a mistake, nothing there
  changes.

Size: medium, one change.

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
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-the-long-one.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
