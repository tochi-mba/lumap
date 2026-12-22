---
id: tool-slide-the-room-home
title: Set-up tool: Slide the Room Home, after a knock, with no new scan
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/scan/reveal.rs, crates/lumap-vision/src/placed.rs, crates/lumap-session/src/follow.rs, crates/lumap-vision/src/shift.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector (needs a scan).

Pitch: Someone knocked the projector; lumap draws the room's own door frames and shelves in light,
and you nudge the projector until the drawing slides back on to the real ones.

The moment: The ghost of the room clicks on to the room, and every surface in the show is right
again with no new scan.

How it works: The edges the scan found are already stored in the projector's own pixels. Drawn as
they are, they lie exactly on the real edges if nothing has moved, and off to one side if it has.
Big arrows on the wall say what to do with your hands: turn left, tip down, twist. Lines that
match turn from amber to white. With a camera the arrows come from a fresh white and black photo,
repeated each time the projector stops moving; with none, you go by eye, which works. If it cannot
be got all the way back, the last few pixels go to the re-align lumap already has.

Settings: `Draw` (edges / edges and my surfaces, default both); `Line` (4 to 12 px, default 6);
`Arrows` (on/off, default on with a camera).

Built from: `ScanData::edges` and `found`; the glow in
`crates/lumap-app/src/editor/scan/reveal.rs`; `compare` and `Placed` in
`crates/lumap-vision/src/placed.rs`; the small-shift refit in
`crates/lumap-session/src/follow.rs`; the "projector moved" alert offers this first.

Hard part: The phone may have moved too, and then the arrows lie.
`crates/lumap-vision/src/shift.rs` already finds the camera's own shift; if it is unsure, drop the
arrows and keep only the drawing, which needs no camera.

Done when: a test moves a synthetic projector by 40 px and 1 degree and the arrows point the right
way for each; on the rig, a knocked projector is back within 4 px in under a minute.

Size: medium. Wow: 4.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. It builds on crates/lumap-vision/src/placed.rs, crates/lumap-session/src/follow.rs and crates/lumap-vision/src/shift.rs (998 lines: any change there must split it first, see `suspect-pairs-used-by-the-decoder`).

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Slide the room home** with the picture: a door frame drawn in light, a little off the real one, with an arrow. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the person is at the projector with
  both hands on it, looking at the wall: nothing needs pressing, the arrows are on the wall.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- It is offered first where lumap says the projector moved (the alert made in
  crates/lumap-app/src/editor/moved.rs, shown from panels/shell_chrome.rs): "The projector was
  knocked. **Slide the room home**" beside today's fix.
- On the wall, large: one instruction at a time, in hand words: "Turn it a little left." "Tip it
  down." "Twist it clockwise." "Stop. That is it." Then: "Back in place. Every surface is right
  again." If it cannot be got all the way: "Close enough. lumap will do the last bit." and the
  existing re-align runs.
- Lines that match change from dashed to solid as well as from amber to white, so it does not
  depend on colour.
- Controls: **Draw** (*edges* / *edges and my surfaces*), **Line** (4 to 12 px), **Arrows** (on
  or off).
- No scan: the tile says "Scan the room first" with the button. Camera unsure whether it moved
  too: the arrows go, the drawing stays, and the wall says "Go by eye: make the lines sit on the
  real edges."
- Nothing in the show is changed by the tool itself. Only the re-align at the end moves
  surfaces, as one undo step, as it does today.
- Safety: lines on a dark ground, no flashing; the white and black photos for the arrows are
  held, not strobed (never more than 3 changes a second).

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: medium. The drawing by eye (no camera) is one change; the arrows from a camera are a
second. Say so when taking it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-slide-the-room-home.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
