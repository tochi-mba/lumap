---
id: room-slow-magic
title: Warm trail: where you walked, the wall glows like embers and cools over seconds
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/warm_trail.rs, crates/lumap-session/src/room/nature.rs]
depends: [warm-trail-keeps-off-a-fast-shadow, warm-trail-dark-where-nobody-could-be-seen]
added: 2026-12-15
---
The first of four effects made for a camera that is 1 to 4 s late, so that lateness is the charm.
The other three are tasks of their own: `room-leans-to-people`, `room-hold-to-wake`,
`room-echo-line`.

**Where it stands (2026-12-22).** The arithmetic is written and not built or run:
`crates/lumap-vision/src/warm_trail.rs` (`WarmTrail`, `Watch`), with its tests; see
`docs/plans/untested/room-slow-magic.md`. Nothing calls it: no person can reach it yet.

**This puts light where people are.** It is never written first: what is left is built, tested and
read by a second agent before it lands. Do not loosen the four promises at the top of that file.

What is left, one change:

1. A `RoomEffect::WarmTrail` in `crates/lumap-core/src/project/camera.rs` (`ALL`, `label` "Warm
   trail", `blurb`, `default_color` about `[1.0, 0.45, 0.15, 1.0]`, and an arm in each `const fn`),
   `room_slug` in `crates/lumap-core/src/autoshow/mod.rs`, an arm in `render_room_effect` in
   `crates/lumap-session/src/room.rs`, and a tile picture in `room_previews.rs` (glowing footprints
   cooling to dark).
2. The caller. `crates/lumap-session/src/room/nature.rs` is the nearest model, with these traps:
   - `shadows::from_camera` returns the last mask for ever and never asks `Seen::stale`; a frozen
     one would let light come up on somebody who has moved. When `seen.stale(now, vision.delay())`,
     give a mask of no size (`Gray::new(0, 0)`): the trail stays dark. `None` is only for a show
     with no camera, since it starts the spot that wanders by itself.
   - `late` is all of it: now less `Seen::taken`, while `Seen::delay_known`; else `None`.
   - `from_camera` also gives no mask when the scan or this projector's mask is missing. That is
     a camera that cannot say, so a mask of no size, never `None`.
   - An empty mask is not proof that nobody is there: see
     `warm-trail-dark-where-nobody-could-be-seen`.
   - The Simulated Wall's shadow is a `Watch` with `late: Some(0.0)`.
   - `apply_clutter_mask` after `render`, as the others do.
3. **A dark wall shows no shadows.** `shadow::mask` counts a place as shadowed only where the
   projector should make it lighter, and `Runtime::shadow_watchers` leaves the effect's own light
   out. Over black this effect finds nobody. Shadow fill answers that with a backlight pool
   (`backlit` in `room.rs`, `shadowplay::pool`), which itself falls on people. Warm trail either
   does the same, with the same steady pool, or says "Needs something light on the wall". Decide,
   and write why.
4. "Cools over" (5 to 60 s, 20 to start with) under the Effect list, with a parameter address. An
   optional field with a default, but it is the show file: a built change.
5. With no camera the panel says "With a camera this answers to people". A test that holds the
   pictures 2 s late: `FakeCamera::stepped_timed` can delay them already.

On a real wall: judge it with the pictures held 2 s late. The trail then shows only once people are
far off or gone, because somebody may have turned back since the last picture. If that is too
little to be worth having, the answer is a quicker camera, not a smaller distance.

The same for every room effect, and so for this one:
- Found in Design, Library, filter "Room FX"; one click on the tile puts it on the whole wall
  (the section says FULL WALL) and Undo takes it off. It is also in the Effect list of a
  room source and in the command palette (`Ctrl+K`, by its name).
- Settings sit in the content panel under the Effect list. The four shared ones are already
  there (`RoomTuning`: intensity, audio, clutter, camera); each setting named above that is new
  gets a labelled control (an accessible name for the UI tests) and a parameter address, so
  OSC, MIDI, cues and undo work with no extra code.
- It fades to nothing before the border of the picture (the one rule in
  `docs/design/room-effects.md`), stays off keep-dark clutter, and obeys the master and
  Blackout at once. In a live show it is content like any other: nothing of the editor goes on
  the wall.
- Safety: no more than 3 flashes a second anywhere (count them on drawn frames, the way
  `crates/lumap-sources/src/generator/flash_tests.rs` does for generators), never full white
  over a large area, and no bright light at head height where people stand.
- Frame time: under 8 ms for one frame at 640 x 360 (a third of 1920 x 1080) on the rig's
  laptop. Measure with `cargo run --release -p lumap-session --features test-sandbox --example
  room_fx_sheets -- <folder outside the repository> <effect> --jobs 1`, which prints how long a
  frame took in each scene, and write the figure in the change. It runs on its own thread, so a
  slow frame makes the effect less smooth, not the show.
- Left running all night it must not grow (memory, particles) or drift into a still, burnt-in
  picture.
- From the phone: nothing new here; starting it from the sofa comes with `remote-sofa-page`.
- Guide: a paragraph in `docs/design/room-effects.md`; a line in CHANGELOG.md; the name in
  `docs/terms.json` if it is a new word.

Done looks like, by the real way in (besides what the task already lists):
- a test in `crates/lumap-session/src/room/tests.rs` (or beside the effect) that runs it
  through `room_stage::Run` in every `Scene` (Silent, Beat, People, ThreeLamps, BlankWall): it
  draws something in each, nothing at the border, and never more than 3 flashes a second;
- a UI test in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` that clicks the tile,
  finds each new setting by its name and takes the effect off again with Undo;
- the contact sheet looked at by a person, and the frame time written down;
- on the real wall, the task's own "on the wall" line.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, w4/room-slow-magic): Written 2026-12-22, not built or run: see docs/plans/untested/room-slow-magic.md
