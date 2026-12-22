---
id: room-unwrap-the-room
title: New room effect: Unwrap the room, paper tears along real edges to show your picture
status: open
priority: 3
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-vision/src/room_view.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(Design on the room)

Pitch: The whole room is wrapped as a present, ribbon round the real door and a bow on the biggest
thing in it; on the count the ribbon slides off, the paper tears along the real edges, and your
picture is underneath, across everything.

The moment: Somebody's birthday, and the room itself is the present.

How it works: It is a way for any room view to arrive. The paper is a sparse pattern of stars or
stripes on black, so the wall is not flooded. Two ribbons cross at the thing that stands out most.
At the signal (a cue, a button, a trigger, or the clock reaching an hour) the ribbon pulls loose
like a snake, then strips tear from the top, each tear wandering until it meets a real edge and
following it. Torn strips curl, fall and fade, and the picture shows where they were. With music
the tears land on beats. No people needed. No scan: not offered.

Settings: What is underneath (any source); when (by hand, at a cue, at an hour); paper (stars,
stripes, hearts) and ribbon colour; how long it takes (5 to 40 s, default 15).

Built from: `SourceKind::RoomView` and `lay_over_room` in `crates/lumap-session/src/room_view.rs`,
`blended_edges` in `crates/lumap-vision/src/room_view.rs`, the section in `roomview.rs`.

Hard part: One picture across different depths only lines up from where the camera stood. Put the
middle of the picture, the face, on the largest flat surface the scan found, and let only its
surroundings run over the rest.

Done when: Before the signal none of the picture is lit, at the end all of it is, and no tear
crosses a long real edge (tests).

Size: medium. Wow: 4.

## Checked against the bar (2026-12-22)

Where it plugs in (seen by grep, 2026-12-22): a room effect is a variant of `RoomEffect` in
`crates/lumap-core/src/project/camera.rs` (`ALL`, `label`, `blurb`, `default_color`,
`needs_camera`). Being in `ALL` puts it in the Effect list and among the Room FX tiles
(`library_section` in `crates/lumap-app/src/editor/panels/steps/room.rs`), in the command
palette (`panels/command_palette.rs`) and on the contact sheets
(`crates/lumap-session/examples/room_fx_sheets.rs`). The drawing is a file in
`crates/lumap-vision/src/room_fx/` built on `fx_kit.rs` (edges round a point, afterglow,
easing, big moments); `crates/lumap-session/src/room.rs` runs it on the room thread at a third
of the projector's size, 30 times a second (`room/nature.rs` is the model for a simulation with
state). What it may read live is `LiveSignals` in `crates/lumap-session/src/room/signals.rs`
(lamps and controllers, trigger, beat, bar energy, the Simulated Wall's pointer) and the
camera's `Seen` in `crates/lumap-session/src/vision.rs`. Its tile picture is a drawing in
`crates/lumap-app/src/editor/panels/steps/room_previews.rs`, whose test wants one of its own
for every effect. This one is in the family "Design on the room": it draws in the camera's picture of the room and is laid over every scanned projector, so beside `RoomEffect` read `SourceKind::RoomView` and `RoomEdges` in `crates/lumap-core/src/project/source_def.rs`, `lay_over_room` in `crates/lumap-session/src/room_view.rs` (680) and the library section "Design on the room" in `crates/lumap-app/src/editor/panels/steps/roomview.rs` (its button is "Put it over the whole room"). Decide in the change which of the two it is; the task's "Built from" points at the room view.

Name: "Unwrap the room" (the choice reads "Arrive as a present"). Picture beside it: a tile of small stars with a ribbon cross on it, one corner torn back to show a picture underneath.

On a real bedroom wall: the room is wrapped: a sparse pattern of stars on black over everything, two
ribbons crossing at the thing that stands out most, a bow on it. At the signal the ribbon pulls
loose like a snake; then strips tear from the top, each tear wandering until it meets a real
edge and following it; torn strips curl, fall and fade, and the person's own picture is
underneath, across the whole room. It ends there: the picture stays. With music the tears land
on beats.

UI/UX for this effect:
- It is "a way for any room view to arrive", so it is offered on a room view, not as a
  Room FX tile of its own: on the panel of something put "over the whole room", a choice
  "Arrive as a present". Without a scan there is no room view, so it is not offered.
- Settings, by these names: "What is underneath" (any source; it is the room view's own
  content), "When" (By hand, At a cue, At an hour), "Paper" (Stars, Stripes, Hearts), "Ribbon
  colour", "How long it takes" (5 to 40 s).
- "Unwrap now" is the button (and the E key, a controller's trigger, a cue). Before it is
  pressed none of the picture is lit; make that a promise the test holds.
- "At an hour": the panel says when ("Unwraps at 20:00") and what happens if lumap was not
  running then ("If lumap is closed at that time it stays wrapped until you press Unwrap
  now").
- "Wrap it again" puts the paper back for the next guest; both are undoable.
- From the phone: the host will want to press it from across the room; until
  `remote-sofa-page` exists, a cue is the way (GO on the phone's Show tab).

Safety, this effect: the paper is sparse marks on black so the wall is not flooded; the reveal of a
bright picture is spread over the 5 to 40 s of tearing, never at once.

The same as for every room effect, except where it is found (see above: a choice on a room
view, not a Room FX tile):
- Turning it on is one click and one Undo; it is also in the command palette (`Ctrl+K`, by
  its name).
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
- a UI test (`ui_tests/room_edges_tests.rs` or `room_fx_tests.rs` as the model) that turns it
  on the real way (see above), finds each new setting by its name and takes it off with Undo;
- the contact sheet looked at by a person, and the frame time written down;
- on the real wall, the task's own "on the wall" line.

Split when taken:
1. Paper, ribbon and the tear that follows real edges, by hand (the task's three
   tests).
2. The other signals: a cue, an hour, the beat.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-unwrap-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
