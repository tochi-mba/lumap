---
id: creature-eyes-in-the-gaps
title: New creature: Eyes in the Gaps, they open in the dark places of your room
status: open
priority: 2
area: library
files: [crates/lumap-core/src/presence.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: Pairs of eyes open in the dark places of your room, under the shelf, behind the lamp,
beside the wardrobe, and watch.

The moment: You step closer and the pair nearest you shuts. The others do not; they look at each
other. The second thing: each pair is somebody, always in the same hole, one sleepy, one nervous,
one who never blinks first.

How it works: The scan knows where the projector's light never reached and where the wall is
darkest. Each hiding place is given one resident for good, so nobody is ever in two places. Two
almond shapes each, 14 to 40 pixels, nothing else lit: the least light of anything here and the
best in a really dark room. They look straight out, which every viewer takes personally, and
glance at movement when the camera sees it. Other creatures passing by are followed by every pair.
They blink on the bar in music and close one by one through the small hours. With no scan they sit
under the lower edge of surfaces. With no camera they watch each other.

Settings: Residents, 2 to 9 (5). Shyness, 0 to 1 (0.5). Colour, warm, cold or each its own (each
its own).

Built from: `unreached_edges`, `darkness_pref` and `clutter_keep` in `RoomFields`,
`crates/lumap-core/src/presence.rs` (`last_pos`), the eyes that follow and blink in
`crates/lumap-vision/src/shadowplay.rs`.

Hard part: eyes drawn right where light cannot reach do not show. Place them 15 to 30 pixels
outside the rim of the dark patch, and test that both eyes land on the same surface.

Walking away: right from everywhere, and the stare improves with more people.

Done when: a test keeps each resident to its own hole for a whole night and no pair straddles a
depth step; a camera hiccup never makes them all shut at once.

Size: small, one or two days. Wow: 4.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-core/src/presence.rs`,
`crates/lumap-vision/src/shadowplay.rs` (eyes that follow and blink) and
`crates/lumap-session/src/room.rs` exist; `unreached_edges`, `darkness_pref` and
`clutter_keep` are in `crates/lumap-vision/src/room_fields/` and `reach` code.

Tile: **Eyes in the Gaps**. Picture: three pairs of small eyes in the dark under a shelf.

A bedroom at night, its own and important: eyes that watch from the dark frighten some
people, and children most. So: the tile's line says what it is ("Friendly eyes open in the
dark corners"); the eyes are round and soft, never slitted or red by default; *Shy to
bold* at "shy" keeps them half shut and looking away; and they are all closed and unlit in
the room's night hours unless *Awake at night* is switched on. It is never started by an
automation at night by itself.

Added to "Done when": a test that with the camera gone for a minute the eyes neither all
shut nor all open (the hiccup case, driven through the session with a gap in frames); a
test with no scan (they sit under surfaces' lower edges) and no camera (they look at each
other); a test that both eyes of every pair are on one surface for 100 seeds.

UI/UX, its own:
- Settings words: *How many* (2 to 9), *Shy to bold*, *Colour* (warm, cold, each its
  own), *Awake at night*.
- A person can send one pair away: click it on the canvas and choose *Not here*; that
  hole stays empty. One undo.
- It is the least light of anything in the Library: the card says "Best in a really dark
  room".

Size: small, one change. It does not need `creatures-one-mind-roads-and-cover` (nobody
walks), but with two projectors each hole must still have one resident: test it.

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
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-eyes-in-the-gaps.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
