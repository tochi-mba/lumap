---
id: tool-plain-or-plaid
title: Set-up tool: Plain or Plaid, shows when the projector is resizing the picture
status: open
priority: 2
area: library
files: [crates/lumap-core/src/project/output.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector.

Pitch: A field that should be perfectly plain; if it turns into tartan, your projector is
squashing the picture and spoiling every fine line.

The moment: You turn off the projector's own keystone and the plaid vanishes from the whole wall
at once.

How it works: The field is made of lines one pixel wide, black and white, so it sends out half of
full light. Any resizing on the way mixes neighbours into greys, and those greys send out far less
light, so bands appear that can be seen from across the room, even out of focus. I tried it in
numbers: an honest picture is an even 50 %; one resized by one per cent shows bands from 23 to 40
%; one squeezed to 1280 wide is an even 29 %. So there are two things to read. Stripes or plaid:
something is stretching it slightly (keystone, zoom, overscan, or a window that does not fill the
display). Plain but darker than the solid patch beside it: the projector has fewer pixels than it
claims. Each comes with what to change. The second use: slide the solid patch until it matches the
field, and that gives the gamma correction for this projector, saved.

Settings: `Patch level` (0 to 100 %, saved as gamma); `Lines` (both ways / across / down, default
both ways).

Built from: `paint_pattern`, which draws unscaled; `ColorAdjust::gamma` in
`crates/lumap-core/src/project/output.rs`; the window size check in
`crates/lumap-app/src/editor/outputs.rs`, which this would also prove from the wall.

Hard part: People will read plaid as a fault in lumap. The words on the wall come first, large:
"Plain is good. See checks? Turn off keystone on the projector." From normal distance the lines
are too fine to bother the eyes, but the bands may not be, so it comes down by itself after two
minutes.

Done when: a test resizes the field to 1900, 1366 and 1280 px and the light of each band matches
the numbers above; on the rig, keystone on and off are told apart in a phone photo.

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
`tool-*` to-dos, in the first one taken. The window size check is in crates/lumap-app/src/editor/outputs.rs; `paint_pattern` draws unscaled.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Plain or plaid** with the picture: a plain grey field beside a tartan one. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the *Patch level* slider is also on
  the phone remote for the owner's role, since the match is judged from across the room.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- On the wall, large, first: "Plain is good. See checks or stripes? Turn off keystone on the
  projector." Under it, when the field is plain but dark: "Darker than the patch? The projector
  has fewer pixels than it says. Set Windows to the projector's own size."
- Controls: **Patch level** (0 to 100 %, a labelled slider) and **Lines** (*both ways*,
  *across*, *down*). When the patch matches, **Save for this projector** writes the gamma
  (`ColorAdjust::gamma`, a project value): one undo step, named "Projector gamma", and the card
  says "Saved for Projector 1. Undo puts it back." Nothing is saved without that button.
- It comes down by itself after two minutes, as said above, with "Taken off to rest your eyes.
  Put it up again any time."
- Mistakes: people will read plaid as a fault in lumap; the first sentence is there for that. A
  projector window that does not fill its display gives plaid too: the card says which it is
  when lumap already knows (the safety bus already says "Projector: not full screen", in
  crates/lumap-app/src/editor/panels/steps/bus.rs).
- Safety: fine black and white lines at half light, still, never moving or flashing. Very fine
  stripes can be unpleasant to look at close up: the card says "Look from across the room".
- Nothing depends on colour: it is grey on grey, bands or no bands.
- `test-patterns-answer-one-question` lists "is the projector resizing the picture" as a later
  part: this tool is that part. Build it once.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: small, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-plain-or-plaid.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
