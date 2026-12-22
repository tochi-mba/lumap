---
id: creatures-one-mind-roads-and-cover
title: A creature is in one place at a time, walks the room's real edges and hides behind real things
status: open
priority: 1
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-session/src/room/whole.rs, crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-vision/src/trace.rs, crates/lumap-core/src/pet.rs]
depends: []
added: 2026-12-15
---
Groundwork for every new creature. A room effect runs one thread per projector, and
crates/lumap-session/src/room/whole.rs copies it onto every scanned projector, so a creature made
as a room effect would live on all of them at once.

One mind: its state sits in Runtime (crates/lumap-session/src/room.rs), is stepped once, and each
projector draws only the part that falls on it. A new source kind beside Room, attached the same
way, refused a second surface on the same projector. Use new files: room.rs and pet.rs are close
to the 1000 lines allowed.

Roads: the ledges, lips, corners and peaks of RoomAnchors and the edge chains that trace.rs and
room_fx/kintsugi.rs already walk become one graph. A trip is a list of legs: walk, climb, leap,
hidden. A hidden leg lasts its real length divided by the creature's speed, so it never leaves one
place and comes straight out of another. What it is doing at any hour comes from the date and the
hour, so a restart finds it where it would have been.

Cover: "hides behind" is a list of mapped surfaces, because their outlines are exact. The scan's
own depth is too coarse for a clean cut, so it is the fallback, trimmed to the nearest scanned
edge.

Pool: a projector cannot darken a wall. Anything with a shadow or a dent carries its own soft
patch of light, fading to nothing over at least 120 projector px and stopping at the room's depth
steps; the shadow is the part left out.

Lamp: a pin named lamp, or the located controller. The controller is located once and not
followed, so a piece must offer Locate again.

Done when: a test with two projectors shows one creature drawn once, crossing from one to the
other with no gap or double; a test walks a thousand trips and finds no leap that the graph does
not allow; hidden legs last as long as the walk would.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `Runtime` (about line 681) and `RoomSource` (about 127)
in `crates/lumap-session/src/room.rs`, which is at 998 lines of the 1000 allowed, so every
line added goes in a new file; `crates/lumap-session/src/room/whole.rs`; `RoomAnchors` in
`crates/lumap-vision/src/room_fields/anchors.rs`; `crates/lumap-vision/src/trace.rs`;
`crates/lumap-vision/src/room_fx/kintsugi.rs`; `crates/lumap-core/src/pet.rs` (898 lines);
room effects are the enum `RoomEffect` in `crates/lumap-core/src/project/camera.rs`;
finding a controller is *Locate controller* (`panels/steps/locate_ui.rs`).

A new source kind is a change to the show file: if it is a new variant with serde
defaults, old lumaps must still refuse or skip it cleanly; if anything existing changes,
bump `SCHEMA_VERSION` with a migration and a literal old file.

Done looks like, added:
- The three tests in "Done when" exist, and the two-projector one renders both outputs
  with the software renderer and compares the seam.
- A test that a restart at any hour finds the creature where it would have been (state
  from the date and the hour).
- A test that a second surface with the same creature on one projector is refused, with
  the words below.
- A test creature (the simplest possible dot that walks the graph) is reachable in the
  app behind the developer's lab only, so the roads can be looked at before the first real
  creature is in; or `creature-the-long-one` lands in the same change. Say which. A
  function with a unit test and no caller is not a feature.
- Frame time: stepping the one mind and building a trip must cost under 0.5 ms a frame
  with a room of 200 edges; the graph is built once after a scan, off the frame loop.
  Measured as `room_fx_sheets` does.

UI/UX (what a person meets from this groundwork):
- One creature across two projectors is one creature: nothing to set.
- The refusal: "The Long One is already on this projector (on Shelf). A creature lives in
  one place. *Move it here* / *Leave it*".
- *Hides behind*: a list of the show's surfaces with a tick each, the same on every
  creature's card, with those standing off the wall ticked at first. An empty list says
  what to do.
- *Locate again* for the lamp: the card says "The controller was found at 21:10. If you
  moved it, press *Locate again*."
- With no scan: roads are the surfaces' own outlines and tops; the card says in one line
  that a scan gives it the real shelves.
- In a show: a creature does only what its cue says; Blackout hides it.
- Docs: a section "How creatures move" in `docs/design/creatures-and-illusions.md`. The
  Docs list below names `docs/design/screens.md`: that is a mistake.

Split when taken: 1. one mind stepped once, drawn on each projector, with the refusal;
2. the road graph and trips with hidden legs timed by length; 3. cover from surfaces'
outlines and the pool of light; 4. the lamp pin and *Locate again*.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creatures-one-mind-roads-and-cover.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (audit section 3, priority inversion): a to-do of that priority has this one in its depends.
