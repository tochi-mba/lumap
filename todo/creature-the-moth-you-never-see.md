---
id: creature-the-moth-you-never-see
title: New creature: The Moth You Never See, only its shadow circles the lamp
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: The big soft shadow of a moth circles your lamp, and there is no moth.

The moment: People look for it between the lamp and the wall. Then you pull the controller's
trigger, its light comes on across the room, and after the time a flight would take, the shadow is
circling there instead.

How it works: The lamp's glow on the wall is projected (leave the real lamp off): a warm pool
fading with distance. The moth is a point moving in front of the wall, and only its shadow is
drawn, with the true sums: near the bulb the shadow is huge, soft and fast, near the wall small,
sharp and slow. Two shaped wings fold with each flap. Sometimes it lands on the lampshade itself,
a tiny dark shape walking on the lit shade. Wingbeats quicken with the music. A hand in the light
sends it up. When the controller is the brighter lamp it leaves, crosses the dark unseen, and
arrives; the first pool dims once it has gone. By midnight it rests on the wall with its wings
flat. No scan is needed, only a click on the lamp. With no controller it stays with one lamp.

Settings: Lamp, a pin (`lamp`). Moths, 1 to 5 (1). Glow, 0.1 to 0.6 frame widths (0.3).
Restlessness, 0 to 1 (0.5).

Built from: `Pin`, `controller_pos` and `trigger_held` in `room/signals.rs`,
`room_fx/light_kit.rs` for warm light, the lamp surface's outline for the shade.

Hard part: a shadow crossing a small pool can act like a flicker. Cap the shadow at a third of the
pool and the crossings at under three a second.

Walking away: a shadow on a wall is right from everywhere.

Done when: a test holds the shadow's size and softness to the geometry at five distances; the
light lost to the shadow never passes a third of the pool; somebody waves a hand to shoo it.

Size: small. Wow: 5.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/room.rs`; `Pin` in
`crates/lumap-core/src/project/mod.rs`; `trigger_held` and the controller's place in
`crates/lumap-session/src/room/signals.rs` (`controller_pos` by that name was not found by
grep: find the real name); warm light in `crates/lumap-vision/src/room_fx/light_kit.rs`.

Tile: **The Moth You Never See**. Picture: a pool of warm light on a wall with the large
soft shadow of a moth in it, and no moth.

Added to "Done when": the geometry test (size and softness at five distances) and the
one-third cap are unit tests; the flicker cap is measured on drawn frames (crossings of
the pool under 3 a second at the highest *Restlessness* and the fastest music); a test
with no controller (it stays with one lamp) and with no pin (the card asks for one click
and draws nothing). "Somebody waves a hand to shoo it" is a try-out card.

UI/UX, its own:
- First run asks one thing: "Click your lamp in the picture." With no scan photo: "Click
  where your lamp is on the canvas."
- The card must say the one odd thing plainly: "Leave the real lamp off. lumap makes its
  glow." Otherwise the real lamp washes the shadow out and it looks broken.
- Settings words: *Lamp* (the pin, with *Move it*), *Moths* (1 to 5), *Glow* (small to
  wide), *Calm to restless*.
- A shadow can unsettle people more than a creature can: the wings are round and slow at
  the default, and at night it rests flat by midnight as the text says.
- The pool of light is the brightest thing here: warm, capped well below white, and it
  dims over 2 s when the moth leaves for the controller, never cut.

Size: small, one change. It needs no scan and not the roads; with two projectors the pool
and the shadow must not be doubled: test it.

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
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
