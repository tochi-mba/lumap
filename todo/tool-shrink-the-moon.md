---
id: tool-shrink-the-moon
title: Set-up tool: Shrink the Moon, focus from across the room
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/focus.rs, crates/lumap-sources/src/overlay.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector.

Pitch: Five grey moons sit in wheels of fine spokes; turn the focus ring and they shrink, and the
smaller the moon, the sharper the picture.

The moment: You focus from across the room by making a moon smaller, with no squinting at small
text.

How it works: Spokes get finer towards the middle of a wheel. Where they are finer than the
projector can resolve, they melt into grey, and that grey disc is the moon. With 60 pairs of
spokes it is about 37 times as wide as the blur's radius: I worked it out at 74 px for a blur of 2
px and 186 px at 5 px, which is where lumap stops calling a picture sharp. So a fault too small to
see becomes a hand wide. Thin marks round the wheel say what each size is good for: text, big
text, shapes only. One moon in the middle and four near the corners show a lens that is sharp on
one side only. With a camera on, a soft tone rises as they shrink, and a thin ring stays at the
smallest size reached: past it, turn back. No camera or scan: the moons do all the work.

Settings: `Wheels` (1, 3 or 5, default 5); `Tone` (on/off, default on with a camera).

Built from: `Editor::scan_pattern` and `paint_pattern` (pixel for pixel, no sharpening in the
way); the bands in `crates/lumap-vision/src/focus.rs` for the marks; a new drawing beside
`crates/lumap-sources/src/overlay.rs`.

Hard part: From 5 m the eye makes a small moon of its own (about 60 px), and a phone may hunt for
focus. Say "take one step closer" once the moon is that small, and only ever compare the camera
with its own best.

Done when: a test blurs the wheel by 1, 2, 5 and 10 px and the measured disc grows in step, within
15 %; on the rig, someone who has never focused a projector gets it right in ten seconds.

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
`tool-*` to-dos, in the first one taken. The sharpness bands are in crates/lumap-vision/src/focus.rs; overlays are drawn in crates/lumap-sources/src/overlay.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Shrink the moon** with the picture: a wheel of fine spokes with a grey disc in its middle. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the person is at the projector's focus
  ring, looking at the wall: nothing needs pressing, and the tone tells them without looking.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- On the wall, large: "Turn the focus ring until the moons are as small as they get." When a
  moon is small enough to fool the eye: "Take one step closer." When one side stays large: "The
  left side is soft: the projector is not square to the wall."
- Controls: **Wheels** (1, 3 or 5) and **Tone** (on or off). The tone is quiet, never louder
  than the music level, and off by default with no camera.
- Marks round each wheel are words, not colours: "small text", "big text", "shapes only".
- With a camera on, the thin ring at the smallest size reached is the only thing lumap adds; if
  the camera's own focus hunts, lumap says so once ("The phone keeps refocusing: trust your
  eyes") and stops the tone.
- Nothing is saved and nothing is destructive.
- Safety: grey and white on black, still, no flashing; the spokes are fine but do not move.
- `test-patterns-answer-one-question` has a card "Is it sharp?" with a star for focus. That is
  the same job. Decide with the owner which one ships, or make this the picture on that card.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: small, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-shrink-the-moon.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
