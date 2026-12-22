---
id: room-slow-magic
title: Four room effects made for a camera that is seconds late
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/paint/mod.rs]
depends: []
added: 2026-12-15
---

The plan: Slow magic.

**What:** A handful of things made for a camera that is 1 to 4 s late, so that lateness is the
charm.
**Why the user would notice:** The room answers people beautifully with the phone they already
own.
**How:** Four that use only what exists after proposals 1 to 3, and that I did not find on the
to-do list:
- **Warm trail:** where you walked, the wall glows like embers and cools over 20 s. Late by
  nature.
- **Echo line:** draw a line in the air; three seconds later the wall draws it back in light,
  smoothed, with a pencil's sound from the laptop. The whole stroke is known by then, so it can be
  made perfect: no shake, no lag to see.
- **The room leans to you:** whatever is on the wall brightens by a quarter on the side where
  people are, over 4 s.
- **Hold to wake:** a ring of light breathes slowly as an invitation. A still hand for 2 s opens
  it. It was moving already, so nobody sees the moment when the camera caught up. Rule for all:
  change over seconds, never in a blink; never put the light *on* a moving hand; show at once what
  lumap knows at once (sound, a ring), and bring what the camera knows later.
**Files:** `vision/room_fx/`, `vision/paint/mod.rs`; the library.
**Needs:** `what-the-camera-should-see` (done); a scan.
**Risk and fallback:** No camera: each has a quiet version that wanders by itself.
**Done when:** Each is judged on the wall with the pictures held 2 s late on purpose, and nothing
on the wall looks like a mistake.
**Size:** medium. **Value:** 4. **Sure:** 3.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.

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
for every effect.

Tiles: "Warm trail" (picture: glowing footprints cooling to dark), "Echo line" (a wobbly line
beside a smooth bright copy), "Hold to wake" (a ring that breathes). "The room leans to you" is
a switch, not a tile (see below).

On a real bedroom wall: Warm trail: where someone walked, the wall glows like embers and cools over 20
s. Echo line: a line drawn in the air comes back three seconds later, smoothed, in light, with
a pencil's sound from the laptop. The room leans to you: whatever is on the wall is a quarter
brighter on the side where people are, changing over 4 s. Hold to wake: a ring breathes slowly;
a still hand for 2 s opens it. Each starts when put on and fades out over a second. All of them
change over seconds, never in a blink, and never put light on a moving hand. With no camera each
has a quiet version that wanders by itself.

UI/UX for this effect:
- These are four things. "The room leans to you" is not a tile of its own picture: it
  changes whatever else is on the wall, so it is a switch ("Lean towards people") on the
  room's settings, not a Room FX tile. "Hold to wake" opens something: say what (the task does
  not): the simplest is that it brings the wall out of dark, the same as the existing wake.
  Decide with the owner before building.
- No camera: each tile still runs its quiet version, and the panel says "With a camera this
  answers to people".
- The camera's lag is the design: test each with the pictures held 2 s late on purpose (the
  task's "done when"). The fake camera in the tests must be able to delay frames.
- Echo line's pencil sound obeys the master volume and quiet hours.
- Suggested settings: Warm trail "Cools over" (5 to 60 s); Echo line "Answers after" (1 to
  5 s); Lean "How much" (0 to 0.5); Hold to wake "Hold for" (1 to 4 s).

Safety, this effect: nothing here may flash by its nature (seconds, never a blink). Warm trail lights
where people just were, not where they are: keep it behind them by at least the camera's lag.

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

Split when taken:
One change each, in this order (cheapest and most forgiving first):
1. Warm trail.
2. The room leans to you (a switch, with a parameter address).
3. Hold to wake (after the owner says what it opens).
4. Echo line (needs the stroke smoothing and a sound).
`crates/lumap-vision/src/paint/mod.rs` is the only file in the front matter; each part adds
its own file under `crates/lumap-vision/src/room_fx/`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
