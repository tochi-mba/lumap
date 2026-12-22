---
id: creature-the-lamplighter
title: New creature: The Lamplighter, one more lamp for every hour since sunset
status: open
priority: 3
area: library
files: [crates/lumap-core/src/sun.rs, crates/lumap-core/src/haptics/lamp.rs, crates/lumap-core/src/light_bridge.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: At real sunset a thin figure with a long pole walks your shelves and lights one small lamp,
and he comes back every hour to light the next.

The moment: His pole touches your game controller across the room and the controller really lights
up. Later you notice you can tell the time: the lamps lit are the hours since sunset.

How it works: He is 120 pixels of long coat, hat and pole, drawn in warm rim light, with a walk
tied to the distance covered. Lamps hang at real corners and the ends of ledges: a soft flame, a
small pool, and a hook of light. The order is fixed from near to far. At the set hour he goes
round backwards and puts them out. If lumap starts at 21:40 the right number are already burning
and he is wherever he should be. Flames lean on the beat. A person standing in his way makes him
lift his hat and wait. With no scan the lamps hang along the tops of the mapped surfaces; with no
controller there is no real lamp in the round.

Settings: Lamps, 3 to 12 (8). Puts them out at, an hour (23:30). Warmth, candle to white (candle).
Lights the controller, on or off (on).

Built from: `crates/lumap-core/src/sun.rs` (`sun_times`), `corners` and `ledges` in `RoomAnchors`,
`crates/lumap-core/src/haptics/lamp.rs` (`ControllerLocation` and the lamp's order of priority),
`crates/lumap-core/src/light_bridge.rs` as the pattern for wall and light bar moving together.

Hard part: the real light must come on as the pole touches, not half a second later. Send the
light bar's colour from the same plan that draws him and start it a frame early.

Walking away: right from everywhere.

Done when: a test at any minute of the evening gives the right count of lamps and one lamplighter;
the light bar's change and the touch fall within 100 ms in a recording; it is still pleasant on
the tenth evening.

Size: medium. Wow: 4.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `sun_times` in `crates/lumap-core/src/sun.rs`;
`ControllerLocation` in `crates/lumap-core/src/haptics/lamp.rs`;
`crates/lumap-core/src/light_bridge.rs`; `corners` and `ledges` in
`crates/lumap-vision/src/room_fields/anchors.rs`; finding a controller in the room is
*Locate controller* (`panels/steps/locate_ui.rs`).

Tile: **The Lamplighter**. Picture: a thin figure in a long coat reaching a pole up to a
small lamp on a shelf corner; three lamps already lit behind him.

Added to "Done when": the count test covers a start at any minute, the day the clocks
change, a place so far north that the sun does not set (he lights at a set hour instead,
and the card says so), and no location known (same). A test with no scan (lamps along the
tops of surfaces) and no controller. The 100 ms between the pole's touch and the light
bar is measured in a recording on the rig: a try-out card. "Pleasant on the tenth
evening" is the owner's to say.

UI/UX, its own:
- Settings words: *Lamps* (3 to 12), *Puts them out at* (a time), *Warmth* (candle to
  white; white is capped below full white), *Lights the controller* (on or off).
- It needs to know where sunset is: it uses the place lumap already has for the sun; if
  none is set the card says "Tell lumap your town for the real sunset" with the button, and
  uses 18:00 until then.
- The controller really lighting up surprises people: the card says so before it happens
  ("At sunset he will light your controller too"), and the controller's light goes back to
  what it was when he puts the lamps out. A controller in a game is left alone.
- The lamps as a clock: say it once on the card ("One lamp for each hour since sunset"),
  so the quiet joke can be found.
- A person in his way makes him wait; he never walks "through" a shadow.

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
  - `docs/rig/controllers.md` -- controller pairing, roles, and room location.
  - `docs/rig/sticks-and-rumble.md` -- stick calibration and haptic feedback.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-the-lamplighter.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
