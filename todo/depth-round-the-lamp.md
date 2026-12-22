---
id: depth-round-the-lamp
title: New 3D piece: Round the Lamp, moons that go behind a real object and cross in front
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/illusion.rs, crates/lumap-sources/src/bands.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: A ring of small moons circles a real object in your room, passing behind it, coming out,
and crossing in front of it.

The moment: A moon crosses the front and slides over the real lamp's own curved side. Then you see
that each has its proper phase: full when it is behind, a thin crescent when it passes between you
and the lamp, because the lamp is their sun.

How it works: Five to nine balls on one or two tilted circles round a chosen surface. Behind the
object they are cut by its outline; in front they are drawn onto it, dark side toward you with a
lit rim, and a small shadow runs across the object under them. The object itself is given a soft
glow from inside, so it is the source of all the light. A little growing and shrinking helps, and
the cutting does most of it. Each moon answers a slice of the music by swelling, and on the last
beat of a phrase they line up. At midnight they all go behind the lamp, one after another, and
stay there until the next evening. A located controller pulls the ring out of round as a heavy
thing would. With no scan, any mapped round surface will do. With no music it simply turns.

Settings: Object, a surface. Moons, 3 to 12 (7). Ring, 1.2 to 3 times the object's width (1.8).
Turns a minute, 0.5 to 8 (2).

Built from: the globe's lit shading in `crates/lumap-sources/src/illusion.rs`, the surface's
outline as cover, `crates/lumap-sources/src/bands.rs`.

Hard part: pale lamps blow out. Cap the light on the object at about a third, as `content.md`
found, and let the crossing moon be a dark disc with a bright rim.

Walking away: behind and in front stay true from everywhere, since the real lamp does the hiding.
The ring slides sideways behind a lamp standing 15 cm off the wall, by 7 cm at 25 degrees, so it
looks centred to about 25.

Done when: a test follows one moon through a turn and finds it hidden, in front and beside in the
right order with the right phase; the light inside the object's outline never passes its cap.

Size: medium. Wow: 5.

Added 2026-12-22 (to-do review): what the bar asks of a content piece.

Where it lives: 3D pieces are picked in Design, in the Library under the filter
"Creatures & 3D" (`crates/lumap-app/src/editor/panels/steps/content_features.rs`, `Filter::Creatures3d`; the section
header is in `panels/steps/content.rs`). The Snow dome is the pattern to copy for a piece with
its own settings card (`crates/lumap-session/src/room/snow_dome.rs`, `crates/lumap-app/src/editor/panels/steps/snow_dome_ui.rs`). Tile
pictures are drawn by `panels/steps/room_previews.rs` and `content_previews.rs`.

On a real bedroom wall: a real lamp or vase glows softly as if lit from inside, and five to nine coin-sized moons circle it, vanishing behind it and crossing its front. The wall behind is dark but for the moons.

How it starts and ends: the moons come out from behind the object one after another over a few seconds; at midnight (and when switched off) they go behind it one by one and stay. Music swells each moon and lines them up on the last beat of a phrase (in the text).

The tile: "Round the Lamp", under "Creatures & 3D". Its picture: a lamp with a ring of small moons, one crossing in front as a dark disc.

UI/UX: the person finds it as a tile and puts it on the wall with one click, like every other
tile; a hover line says the pitch in one sentence. The settings named above are sliders and
choices on its card, each with an accessible name (`labelled_by`, `from_label`) and a parameter
address in `lumap-core::project` so OSC, MIDI, cues and undo work. With no scan the card says so
in one line with the next step ("Scan the room to let it use your shelf", linking to Rig) and the
piece runs its no-scan form, never an empty wall. Removing the tile is undone with Ctrl+Z. During
a show it draws only inside the projector's picture and never over the blackout. The phone
remote needs nothing new: it is reached wherever tiles already are. "Object" is a list of the surfaces by name with the accessible name "Object the moons circle"; with no round surface the card says "Pick a surface for the moons to circle".

Frame time: 8 ms a frame is the target for the whole wall with this piece on it. Measure it with `crates/lumap-session/src/pace.rs` (`p95_ms`, `part_ms`) in a session test that plays the piece for 600 frames at 1920 x 1080 on the software path, and say the p50 and p95 in the PR; what only the rig can show (the weak laptop, two projectors) is a `tryout/` card, never a claim.

Safety: no more than 3 flashes a second whatever the music does (cap the beat's answer, as `validate.rs` warns for generators), no full white (cap the brightest part at about a third on pale things, as the task says), and no light aimed where a face would be when a person stands in it: it rests or dims under the beam-dimming rule (`docs/rig/beam-dimming.md`).

Done looks like, added: a UI test in `crates/lumap-app/src/editor/ui_tests/` (beside `room_fx_tests.rs` or
`content_tests.rs`) clicks the tile, sees the piece as the surface's content, changes one setting
by its label and undoes it; the software render of one fixed moment is a golden or a checked
picture; the guide (`docs/design/creatures-and-illusions.md`) gets a section with a picture and
`CHANGELOG.md` a line under Unreleased.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-round-the-lamp.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
