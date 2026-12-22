---
id: creature-copycat
title: New creature: Copycat, it wears whatever part of your room it last sat on
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/pet.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: A soft, many-armed thing wears whatever part of your room it last sat on, so a walking
piece of your own poster crosses the bare wall.

The moment: You recognise the pattern sliding over the white wall as your bookshelf. Shine a torch
where it vanished and it blushes and runs.

How it works: The body is six boneless arms and a low dome, melted together from simple shapes,
about 200 pixels across. Its skin is the scan's colour photo, sampled from the place it last
rested, bent a little over the dome. When it moves it keeps the old picture and takes two seconds
to recolour from the edges in. Still, it hides the honest way: it goes dark, all but two slit
eyes, because in a dark room a lit patch is never camouflage. It picks resting places with strong
colour and pattern, reached along roads and under cover, and prefers the dark side of the room
early and the lamp's side late. Loud passages make stripes run over it. A torch, the controller's
light or a hand finds it. With no scan photo it copies the content on the surface beneath. With no
people it keeps moving from hide to hide every few minutes.

Settings: Size, 0.06 to 0.25 of the frame's height (0.15). Boldness, how soon it moves again, 10
seconds to 10 minutes (90 s). Startles, on or off (on).

Built from: `ScanData::photo`, the spot and shadow reports in `crates/lumap-session/src/vision.rs`
(`Seen`), `albedo_luma` and `clutter_keep` in `RoomFields`, shape blending from
`crates/lumap-sources/src/pet.rs`.

Hard part: photo colours thrown back on a wall go grey. Raise the saturation, drop the dark half
to black, and choose resting places by colourfulness, so it always carries something you can name.

Walking away: flat on the wall, right from everywhere.

Done when: a test picks the most colourful of three patches; a still body lights under 1 percent
of its area; in a photo of it crossing plain wall a stranger can say where in the room it came
from.

Size: medium. Wow: 5.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/vision.rs`,
`crates/lumap-sources/src/pet.rs` and `crates/lumap-session/src/room.rs` exist;
`albedo_luma` and `clutter_keep` are fields of `RoomFields`
(`crates/lumap-vision/src/room_fields/`).

Tile: **Copycat**. Picture: a soft many-armed shape on a plain wall wearing a patch of
bookshelf, on dark.

Privacy, its own and important: its skin is the scan's photo of the room, thrown back on
the wall. A room photo can hold a face in a frame, a letter, a screen. So: it samples only
from places the scan marked as things (not people; a scan with a person in it is not
used), it blurs detail finer than about 2 cm so nothing can be read, and the card says
"It wears colours and patterns from the photo of your room. The photo stays on this
computer." A recording or the audience view shows only what the wall shows. With the
camera's consent off or the photo deleted, it copies the content under it, as the text
says.

Added to "Done when": a test that no text in a made photo (a page of letters) stays
readable in the skin (the blur holds); a test with no photo; a test that a torch spot or a
hand report through the session makes it startle once and not again for a stated time.
"A stranger can say where it came from" is a try-out card.

UI/UX, its own:
- Settings words: *Size*, *Moves again after* (10 s to 10 min), *Startles* (on or off).
- Still, it is nearly dark by design: the card says so ("When it hides it goes dark; only
  its eyes show"), so nobody thinks it broke.
- Safety, its own: stripes on loud passages move slowly (no faster than 3 a second); the
  blush is a soft colour, not white.

Size: medium, one change after `creatures-one-mind-roads-and-cover`.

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
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-copycat.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
