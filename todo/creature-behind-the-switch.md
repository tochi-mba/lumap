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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
