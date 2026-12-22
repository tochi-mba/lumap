---
id: tool-one-ball
title: Set-up tool: One Ball, see lost frames and hear a slow speaker
status: open
priority: 3
area: library
files: [crates/lumap-session/src/pace.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [sound-delay-that-measures-itself]
added: 2026-12-15
---
Kind: tool. Goes on: the whole projector.

Pitch: A white ball bounces on your real shelf with a click: if it splits into a red one and a
blue one, frames are being lost, and if the click comes late, your speaker is slow.

The moment: You slide one control until the sound lands with the ball, and from then on every show
is in time.

How it works: It is two balls. The red one moves one step for every picture lumap draws; the cyan
one moves by the clock. Red and cyan light add up to white, so in step they are one white ball.
Each lost frame leaves red a little behind, and the gap grows so that it can be seen from the
sofa; they meet again every ten seconds and a number says how many were lost, with the part of
lumap that was slow. The click plays through the same path as the songs. Bluetooth speakers are
often a fifth of a second late, and I found no setting for that in lumap today. No scan: it
bounces on the bottom of the picture. With a scan it lands on a real ledge.

Settings: `Sound delay` (0 to 500 ms, default 0, saved for this computer: it is the hand-set face of the delay per sound output that sound-delay-that-measures-itself keeps in the preferences, the same number, not a second one, and a preference, not a live value with a parameter address); `Test` (picture / sound
/ both, default both).

Built from: `percentiles`, `Costs::bottleneck` and `Pace` in `crates/lumap-session/src/pace.rs`;
`RoomFields::anchors.ledges`; the mixer in `crates/lumap-sources/src/audio/mixer.rs` and
`sink.rs`, which already allows for how late `ffplay` is but not for the speaker after it.

Hard part: "Lost" needs a right number of frames to compare with. Use the display's refresh rate
if it is known, otherwise the steadiest five seconds seen, and say which was used.

Done when: a test with one late frame in a hundred opens exactly that gap, and the saved delay
moves the place the jukebox reports by the same amount; on the rig, a Bluetooth speaker is set by
ear in 20 seconds.

Size: small to medium. Wow: 3.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. The frame costs are `Pace` and `Costs::bottleneck` in crates/lumap-session/src/pace.rs; the mixer is crates/lumap-sources/src/audio/mixer.rs and sink.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **One ball** with the picture: a white ball over a shelf, with a red and a blue edge. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the *Sound delay* slider is also on the
  phone remote for the owner's role, so it can be set by ear from the sofa.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- On the wall, large: "One white ball: all good. Two balls: lumap is dropping pictures." and,
  every ten seconds, the count in words: "2 pictures lost in the last 10 s (slow part: the
  camera)". For sound: "Slide until the click lands with the bounce."
- Controls: **Sound delay** (0 to 500 ms, a labelled slider with the number, arrow keys move it
  by 5 ms) and **Test** (*picture*, *sound*, *both*).
- One setting, not two: `sound-delay-that-measures-itself` is an open to-do that wants the same
  delay measured by itself. Whichever lands first owns the setting; the other uses it. A search
  on 2026-12-22 found no sound-delay setting in crates/ yet. `test-patterns-answer-one-question`
  also lists "is it smooth, is the sound in time" as a later part: this tool is that part.
- The delay is saved for this computer (the settings file), not in the show, and applies to
  every show. Changing it is not undone by Ctrl+Z; the card has *Back to 0*.
- No sound device: the sound half says "No speaker found. Check the sound settings." and the
  picture half still works. No scan: the ball bounces on the bottom of the picture.
- Red and cyan carry the meaning, so say it in shape too: when frames are lost the two balls
  are drawn apart, which a colour-blind person sees as two balls whatever their colours.
- Safety: a small ball on a dark ground; the click is quiet and never louder than the music
  level; nothing flashes.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: one change for the picture half and one for the sound half if the mixer needs work.
Say which when taking it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-tool-one-ball.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C16: the setting belongs to sound-delay-that-measures-itself; this tool is its hand-set fallback screen and reads and writes the same number. Added to depends.
