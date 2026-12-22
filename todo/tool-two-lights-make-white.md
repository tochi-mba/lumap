---
id: tool-two-lights-make-white
title: Set-up tool: Two Lights Make White, line up two projectors by colour
status: later
priority: 3
area: library
files: [crates/lumap-core/src/blend.rs, crates/lumap-vision/src/overlap.rs, crates/lumap-core/src/project/output.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: two whole projectors where they overlap. (Several projectors are a "later"
item on the to-do list, so this waits with them.)

Pitch: One projector draws in red and the other in cyan, and where they truly meet the lines turn
white.

The moment: One nudge and a whole grid of coloured ghosts snaps to clean white.

How it works: Red and cyan light add to white, so being out of line shows as two colours with no
explaining. A coarse cross gets you within 10 px. Then a comb, as on a caliper: thin red teeth 40
px apart and cyan teeth 41 px apart, so only one pair lines up fully and turns white, with its
neighbours fading to colour on both sides. Each pixel out of line moves the white one by a whole
tooth, 40 px, so one pixel can be read from the sofa; a mark shows where it should sit. The last
step fills the overlap: if it looks pink, the red projector is brighter there, and if blue, the
other one. Turn one down until it is white, and the brightness is even too. No camera or scan is
needed.

Settings: `Step` (cross / comb / brightness); `Which one moves` (left / right, default right).

Built from: two surfaces over the overlap, each with its own colour of the pattern; `suggest` in
`crates/lumap-core/src/blend.rs` and `crates/lumap-vision/src/overlap.rs` for where they overlap;
output brightness and `gain` in `crates/lumap-core/src/project/output.rs`.

Hard part: The soft edges already fading each projector would hide half the comb. Turn the blend
off while the tool is up and put it back after.

Done when: a test adds the two renders in linear light at shifts of 0, 1 and 3 px, and the whitest
tooth moves by 0, 40 and 120 px.

Size: small. Wow: 4.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. Where two projectors overlap comes from `suggest` in crates/lumap-core/src/blend.rs and crates/lumap-vision/src/overlap.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Two lights make white** with the picture: red and cyan lines that meet in a white one. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the person is at one projector,
  nudging it and looking at the wall; **Step** and **Which one moves** are also on the phone
  remote for the owner's role.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- It is parked (`status: later`) until several projectors are worked on. The tile is offered
  only when the show has two projectors that overlap; with one, it is absent.
- On the wall, large, per step: "Move the right projector until the two crosses are one white
  cross." "Now the comb: nudge until the white tooth sits on the mark." "Is the middle pink?
  Turn the left one down. Blue? Turn the right one down."
- Controls: **Step** (*cross*, *comb*, *brightness*) and **Which one moves** (*left*, *right*).
  The brightness step changes a project value (output brightness, `gain`): one undo step, named
  "Match the projectors", written only on **Keep it**.
- The edge blend is turned off while the tool is up and must come back whatever ends the tool:
  the second click, Escape, the 20 minutes, a scan, going live or lumap closing. A test for each.
- Red against cyan cannot be told apart by everybody. The comb also works by brightness (the
  matching tooth is the brightest), and the card says "Look for the brightest tooth".
- Safety: thin lines on dark; the brightness step fills only the overlap, under full white;
  nothing flashes.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: small, as marked, once two projectors exist in the test room.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-two-lights-make-white.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
