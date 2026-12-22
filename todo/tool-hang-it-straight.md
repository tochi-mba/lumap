---
id: tool-hang-it-straight
title: Set-up tool: Hang It Straight, level lines and nail marks from one sheet of paper
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-core/src/geom.rs, crates/lumap-session/src/square.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector, on the main wall.

Pitch: Tape one sheet of paper to the wall, fit a box of light to it, and the wall becomes a
ruler: level lines, centimetres and marks for where the nails go.

The moment: You hang three frames, evenly spaced and level, without a tape measure.

How it works: A sheet of A4 has a known size. Drag four corners of light on to its corners and
lumap knows how its pixels lie on the wall and how big they are. Type in the frames ("three, 40 by
50 cm, 8 cm apart, middle at eye height") and their outlines appear at full size, with a cross at
each hook. It can also answer "how big is the picture", "is this screen straight", and measure
anything on the wall between two points. Which way is up comes from the long edges of a real door
or window in the scan, or from a spirit level against the bottom line. No scan: the sheet alone is
enough.

Settings: `Sheet` (A4 / Letter / bank card, default A4); `Frames` (number, size and gap); `Middle
at` (100 to 200 cm, default 150); `Units` (cm / inches, default cm).

Built from: corner dragging in `crates/lumap-app/src/editor/handles.rs`; `Homography` in
`crates/lumap-core/src/geom.rs`; `crates/lumap-session/src/square.rs`; the door edges in
`ScanData::found`.

Hard part: A pixel of error on a 30 cm sheet grows to several millimetres two metres away. After
the first fit, ask for a second sheet at the far end and fit both together; print the likely error
on the wall ("within 4 mm").

Done when: a test with 1 px of shake on the corners keeps a line two metres long level to 5 mm
with two sheets; on the rig, a spirit level agrees.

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
`tool-*` to-dos, in the first one taken. It builds on crates/lumap-app/src/editor/handles.rs, `Homography` in crates/lumap-core/src/geom.rs and crates/lumap-session/src/square.rs, as said above.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Hang it straight** with the picture: a level line with three frames on it. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the phone remote gets the same card
  for the owner's role, so corners can be nudged and frames typed while standing at the paper.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- Steps, one sentence each, on the wall and on the card: "1. Tape a sheet of A4 paper flat on
  the wall." "2. Drag the four corners of light onto the paper's corners." "3. Type your
  frames." The corners are dragged on the canvas as surface corners are, and nudged with the
  arrow keys (1 px, 10 px with Shift).
- The frames are plain fields with units beside them: *How many*, *Width*, *Height*, *Gap*,
  *Middle at* (cm or inches by *Units*). The wall shows each outline at full size, a cross at
  each hook, and the likely error in words: "within 4 mm".
- Mistakes: the wrong sheet chosen makes everything 6 % wrong, so the wall always names the
  sheet ("A4, 21 by 29.7 cm"). Corners crossed or the box far from a rectangle: "The corners do
  not look like a sheet of paper. Put each corner of light on a corner of the paper." Frames
  that do not fit the wall: "Three frames need 144 cm. This wall has 120."
- Nothing is saved in the show and nothing is destructive: taking the tool off removes the
  lines. The sheet and units are remembered for next time.
- Twenty minutes is short for hanging frames: with this tool up, any press of a key, the phone
  or a controller counts as a hand, and one minute before it comes off the wall says "Still
  hanging? Press any key to keep the lines."
- Safety: thin lines on a dark ground, no flashing, under full white. The person stands in the
  beam with a drill: the card says "Do not look into the projector", and beam dimming applies.
- The lines carry their meaning by shape and words (a cross is a hook, a dashed line is level),
  not by colour.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: one change after the first tool has brought input to the tool stage. The second sheet
for accuracy can be a follow-up; say so if it is left out.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-hang-it-straight.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
