---
id: creature-behind-the-switch
title: New creature: Behind the Switch, the light switch opens like a front door
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/pet.rs, crates/lumap-core/src/pet.rs, crates/lumap-vision/src/wand.rs, crates/lumap-core/src/sun.rs, crates/lumap-sources/src/room_light.rs, crates/lumap-core/src/presence.rs, crates/lumap-core/src/project/clockface.rs, crates/lumap-sources/src/game_sfx.rs]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

The cuckoo uses the same opening plate, so it is what this creature does on the hour and not a
widget of its own.

Pitch: Light leaks round the edge of your real light switch, the plate swings open like a front
door, and a small hooded someone with a lantern squeezes out to walk your shelves.

The moment: It is too big for the door, so it pops out in stages like a cat through a fence. Then
somebody turns on the real light with that switch, and it is caught in the open: it covers its
eyes and stands still until the room is dark again.

How it works: The body is one soft hooded shape with two dot eyes and a round lantern on a stick,
blended from simple shapes as Mote is, and about one and a half times the height of the plate once
out. The lantern does the work: a warm glow on the ledge it walks. It keeps hours. By day it is
in, with the light on round the plate. At dusk it goes on its rounds along the ledges, hidden for
as long as it takes behind real things. About 23:30 it comes home by the way it went, and the
light round the plate goes out five minutes later. Music makes it knock on the plate from inside,
in time. The first person seen each evening gets a wave. It hangs its lantern on a located
controller. If *Under the Wallpaper* is also up, it stops to tap the lump. The room light coming
on is a jump in the live camera's brightness outside the part the projector lights
(`ScanData::lit`; this reading is new, today's camera reading is only taken while the projector is
dark), or in the phone's light sensor. With neither, that joke is simply missing. With no scan or
pin it asks you to click the switch in the photo; failing that, a small door is drawn at the end
of the surface's ledge line.

Settings: Home, a pin (`switch`). Out from and until (dusk, 23:30). Size, 1 to 2.5 times the door
(1.5). Shyness, 0 to 1 (0.5).

Built from: `crates/lumap-sources/src/pet.rs` (shape blending, stride tied to distance),
`crates/lumap-core/src/pet.rs` (`path_along_ledge`, gaps), `Pin`,
`crates/lumap-vision/src/wand.rs` (`pick`, the plate's outline from a click),
`crates/lumap-core/src/sun.rs`, `crates/lumap-sources/src/room_light.rs`,
`crates/lumap-core/src/presence.rs`.

Hard part: a pin is only a point, and the leak of light must sit exactly on the plate's edge. Pick
the outline round the pin; a white plate on a white wall will defeat that, so show a four-corner
frame on the wall and let the user nudge it once.

Walking away: the leak is on the plate, so it is right anywhere. The open plate stands 8 cm out
and holds to about 36 degrees.

Done when: a test runs a whole day at speed and the creature is always in one place, home at dawn
and by the set hour; a step up in room light freezes it; the leak photographs on the plate's edge,
not on the wall beside it.

Size: medium. Wow: 5.

Also asked for as "Cuckoo in the light switch" (widgets), to fold in:

Pitch: The light switch is a cuckoo clock: on the hour two little shutters of light swing open
round the plate and a bird comes out and bows the hour.

The moment: The first time, nobody is looking at the light switch. Then it calls.

How it works: Between hours only two pine cones are lit, hanging from the switch on fine chains.
The right one sinks as the hour goes by, so its length is the minutes, and is wound up again at
the hour. On the hour warm light leaks round the plate, the shutters open beside it, the bird bows
once for each hour, and the hour stands beside it as a large number for four seconds. Once at the
half. Second thing: at night it comes out in a nightcap and only nods. No scan needed, only the
pin. No music or people needed.

What a guest sees: A bird lives in your light switch.

Where the information comes from: The computer's clock.

Private: Nothing.

Missing or stale: Nothing can go missing. With no pin it asks for one in the inspector and draws
nothing on the wall.

Hard part: It must sit exactly on the plate. Start the shutters ten pixels outside it and put only
a soft glow on the plate itself, so a small error is hidden by the light.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): every file in the front matter exists; `path_along_ledge`
is in `crates/lumap-core/src/pet.rs`; `Pin` is in `crates/lumap-core/src/project/mod.rs`;
`sun_times` is in `crates/lumap-core/src/sun.rs`. Reading the room light from the live
camera outside the lit part is new, as the text says.

This file is two things on one plate: the creature, and the cuckoo on the hour. Build the
creature first; the cuckoo is its hour behaviour and comes second.

Tile: **Behind the Switch**. Picture: a light switch with warm light round its edge and a
small hooded figure with a lantern half out of it, on dark.

Added to "Done when":
- Placing: a UI test clicks the switch in the room photo, sees the four-corner frame, and
  nudges it with the arrow keys; with no scan it draws the small door at the end of the
  ledge.
- The freeze when the room light comes on is driven by a made camera frame through the
  session, and with no camera and no phone sensor the test shows nothing breaks.
- The cuckoo: a test steps across each hour of a day and counts the bows; the half hour
  gives one; at night it only nods; with no pin nothing is drawn and the inspector asks for
  one.
- "The leak photographs on the plate's edge" is a try-out card on the real wall.

UI/UX, its own:
- First run asks for one thing in plain words: "Click your light switch in the picture."
  with the room photo. Then: "Is the frame on the switch? Nudge it with the arrow keys,
  then press *That is it*." *Skip* draws the small door instead.
- Settings words: *Home* (the switch), *Out from* and *Home by* (times, "dusk" as a
  choice), *Size*, *Shy to bold*, and for the cuckoo *Calls the hour* (on or off) and
  *Quiet at night* (on by default). The hour's number beside the bird is large and not the
  only tell (the bows count it too).
- The cuckoo makes no sound unless game or room sounds are on; say where.
- Safety, its own: the real room light coming on changes what the camera sees: the
  creature only stands still, it never flashes or brightens. The leak round the plate is
  dim (a guide to the switch in the dark is welcome, a glare is not).
- Docs also: `docs/design/widgets.md` only to say that the cuckoo is this creature.

Split when taken: 1. the plate (pin, outline, frame, leak of light) and the creature
coming out and going home by the clock; 2. its rounds along the ledges with cover (needs
`creatures-one-mind-roads-and-cover`); 3. caught by the room light, music, the wave, the
controller's lantern; 4. the cuckoo on the hour.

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
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-behind-the-switch.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
