---
id: tool-last-line-you-can-read
title: Set-up tool: Last Line You Can Read, the smallest words your room allows
status: open
priority: 3
area: library
files: [crates/lumap-session/src/scan/text_bands.rs, crates/lumap-vision/src/focus.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---
Kind: tool. Goes on: each surface in turn.

Pitch: An eye chart for your projector: sit where you always sit and press down until you cannot
read it, and lumap never puts up smaller words than that again.

The moment: The bottom line, when somebody walks up to it, says "you cheated, go and sit down".

How it works: Lines of short random words, 72 px tall at the top and then 52, 38, 28, 20 and 14
px, in the same font as the clock and the notifications. You press down for each line read; the
last one is saved for that surface. Surfaces take turns, since one wall can be sharp and the box
beside it soft. Widgets and banners then know the smallest size that works there, and the Library
says "too small to read on the box from your seat" before you put something up. No camera: your
eyes are the instrument. With a scan it starts from what the scan already guesses, so two presses
are enough.

Settings: `Where I am` (name of the seat, default Sofa); `Words` (plain / silly, default silly).

Built from: `on_surface(scan, surface, min_height_px)` and `find` (there is no `suggest_text_bands`) in
`crates/lumap-session/src/scan/text_bands.rs`, which needs exactly this number;
`crates/lumap-vision/src/focus.rs`; `best_text_hint` in
`crates/lumap-app/src/editor/panels/steps/content_features.rs`.

Hard part: The saved number has to be used, or it is only a game. Finish it with the three places
that read it: text bands, the Library's warning and widget sizes.

Done when: the number is saved per surface, undone in one step, and a test shows that a band
smaller than it is no longer suggested.

Size: small. Wow: 3.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. The number's readers are `find` and `on_surface` in crates/lumap-session/src/scan/text_bands.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Last line you can read** with the picture: six lines of words getting smaller. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: here they sit in their usual seat,
  so the answer comes from the Down key, a controller button or the phone remote (two large
  buttons, **I can read it** and **I cannot**).
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- On the wall: the lines of words, an arrow at the line being asked about, and one sentence:
  "Sit where you always sit. Can you read this line?" After the last answer: "Done. lumap will
  not write smaller than this here." Then the next surface, named ("Now the box").
- Keys: Down or Enter for "I can read it", Up to go back a line (the likely mistake is one
  press too many), Escape to stop. A surface can be skipped: **Skip this one**.
- What is saved: one number per surface, as one undo step for the whole run ("Smallest words").
  It is shown afterwards in the surface's inspector in words, with the number for the expert:
  "Smallest words here: 28 px, from the Sofa", with *Measure again*.
- Where it is used must be visible, or it is only a game: the Library's warning reads "Too small
  to read on the box from your seat", and a widget that would be too small says so in its
  inspector with *Make it bigger*.
- No surfaces yet: the tile says "Map a surface first".
- Safety: white words on a dark ground, under full white, no flashing. The joke line ("you
  cheated, go and sit down") is fine for *silly* and absent for *plain*.
- Nothing is told by colour: the arrow and the words carry it.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: small, as marked, but it is not done until the three readers use the number (text
bands, the Library's warning, widget sizes). If only the measuring lands, split the readers off
as their own to-do and say so.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-last-line-you-can-read.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 4: suggest_text_bands does not exist; the functions are find and on_surface in crates/lumap-session/src/scan/text_bands.rs. Reworded.
