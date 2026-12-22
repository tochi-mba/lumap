---
id: screens-film-lights-the-room
title: Idea: the film on the wall lights the rest of the room in its own colours
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/room_light.rs, crates/lumap-core/src/project/source_def.rs, crates/lumap-app/src/editor/panels/steps/room.rs]
depends: []
added: 2026-12-15
---

An idea, not asked for. On a film night the picture is on one surface and everything round it is
dark, though the projector reaches it.

What: a look, *Light from the film*: the edges of a chosen screen or film become a soft glow on the
surfaces round it, as lamps behind some televisions do. One slider, *How much*, starting low, with a
top brightness so that the film keeps its blacks. The room lamp (docs/ambient/room-lamp.md) may take
the same colour.

How: read the newest picture's edge strips at a tiny size (16 x 9), smooth over about half a second,
at most three changes of brightness a second (flashing can trigger seizures), and draw a wide soft
field from the film's place. It works on lumap's own films at once and on captured windows when they
exist.

Edges:
- Covered screen or blackout: the glow goes too, or it would tell what is hidden.
- Black bars: skip rows that stay black for five seconds.
- A protected film arrives black: no glow, and the panel says why.
- No light on the film's own surface: the glow is cut by its outline.

Done when: a made-up film with a red left and a blue right side lights its two neighbours so in a
golden test, and the owner likes it on the wall.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

"Light from the film" is not found by grep: it is new. Looks are generators in `crates/lumap-sources/src/generator/`; a look that reads another source's picture has a neighbour in room views (`crates/lumap-session/src/room_view.rs`). The room lamp: `docs/ambient/room-lamp.md`. Flash rule for generators: `generator/flash_tests.rs`. Goldens: `tests/golden/`, with the lumap-render skill.

## On a real bedroom wall

- A film plays on the door. The wall round it glows faintly in the colours at the film's edges: blue from a sky on the left, warm from a lamp on the right. The glow is widest next to the film and gone within about a metre.
- Start: fades in over 2 s when the film starts. End: fades out over 2 s when the film stops, is covered or blacked out; never left on alone.
- Music: none of its own; it follows the film. People: it reads no camera. It is soft, low light, so it adds little glare; keep it under the cap stated below so a person crossing the room is not dazzled.
- Safety: at most three changes of brightness a second (in the task), smoothed over half a second; top brightness capped (say the number, start at 25 %); never white.
- Frame time: reading 16 x 9 edge strips and drawing a soft field must stay under 1 ms of the 8 ms frame; measure with a timed loop in a test and write the number in the change.
- Tile: *Light from the film*; picture: a small bright rectangle with a soft coloured glow round it on a dark wall. One line: "The wall round your film glows in its colours."

## UI/UX

- Where: Design > Library with the other looks, and offered once on a film's or screen's panel: "Let the wall round it glow?" *Turn it on*.
- One slider, *How much* (accessible name "Light from the film: how much"), with an address, MIDI learn and one undo step. A choice of which film it follows when there are several, by name.
- Words for failures: "This film is protected and arrives black, so there is no glow."; with no film on any surface: "Put a film or a screen on a surface first."
- Covered screen or blackout: the glow goes with it (it would tell what is hidden). Tested.
- Guide: `docs/design/looks.md` and `docs/design/screens.md`. CHANGELOG under Added.

## Done looks like

The golden in the task (red left, blue right lights its two neighbours so), plus a test that covering the film removes the glow in the same frame, plus the flash test, plus a UI test that turns it on from the film's panel and moves the slider. "The owner likes it on the wall" is a try-out card in `tryout/`, not a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-lamp.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-film-lights-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
