---
id: light-fade-the-room
title: Light: Fade the Room, your real room turns black and white and then goes away
status: open
priority: 1
area: library
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-vision/src/shadow.rs, crates/lumap-session/src/room/light_fx.rs, crates/lumap-vision/src/studio.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [what-the-wall-gives-back]
added: 2026-12-15
---

Kind: scenery. Goes on: the whole projector (needs a scan).

Pitch: The colour drains out of your real room until it is a black-and-white film, then the doors
and shelves fade away too and only blank mist is left.

The moment: The red cushion is grey. Then you step into the light and you are the only thing in
colour.

How it works: In a dark room the projector is the only lamp, so it decides what every object sends
back. For black and white, each spot gets the colour of light that cancels its own colour (more
blue and green on red things) and keeps its brightness. For blank, each spot gets light in inverse
proportion to what it reflects, so pale door and darker wall come out the same grey. One slow
slider runs from true to grey to blank and back, over a minute. While the camera watches, the
place where a person stands gets plain white light instead, so people keep their colour. No people
or no camera: the room fades and returns by itself. No scan: the tile says it needs one and offers
it.

Settings: `How far` (colour / black and white / blank, default black and white); `Time to fade` (5
to 120 s, default 40); `Light level` (20 to 80 %, default 45); `People keep their colour` (on/off,
default on).

Built from: `ScanData::photo`, `white`, `black` and `map`
(`crates/lumap-session/src/scan/data.rs`); `RoomFields`
(`crates/lumap-vision/src/room_fields/mod.rs`); the linear-light sums in
`crates/lumap-session/src/state/editor_ops.rs`; people from `crates/lumap-vision/src/shadow.rs`;
runs as a room effect in `crates/lumap-session/src/room/light_fx.rs`.

Hard part: Being two pixels off draws bright and dark lines along every edge, and phone cameras
bend colours. Show the correction, photograph it, correct again, two or three rounds (about 10 s
with a slow phone), and soften it by the projector's own blur there. Very dark or very saturated
things cannot be fixed (light only adds), so clip them and aim for the level a quarter of the room
can reach, not all of it.

Done when: in the synthetic room (`crates/lumap-vision/src/studio.rs`, with coloured faces) the
spread of brightness over the readable wall falls to under a quarter of what it was, and average
colour strength to under a fifth. On the rig, a photo at "blank" where a visitor has to look for
the door.

Size: large. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** `ScanData` in crates/lumap-session/src/scan/data.rs, `RoomFields` in crates/lumap-vision/src/room_fields/mod.rs, people from crates/lumap-vision/src/shadow.rs, room effects in crates/lumap-session/src/room/light_fx.rs, the synthetic room in crates/lumap-vision/src/studio.rs. It waits for todo/what-the-wall-gives-back.md (what each place reflects), which todo/hide-the-walls-own-pattern.md and todo/light-try-a-paint.md also need: one reflectance picture for all three, never three. The Light tiles are drawn by `render_light_tiles` in crates/lumap-app/src/editor/panels/steps/content_drop.rs (`Tile::LastLight`, `Tile::BorrowColour` and `Tile::HiddenStrip` in panels/steps/content.rs are the models); a tile built as a `RoomEffect` (crates/lumap-core/src/project/camera.rs) also needs its drawing in `OWN` in panels/steps/room_previews.rs. UI tests for these live in crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs and content_tests.rs.

**On the wall:** the room lit evenly at a low level, in its own colours. Over 40 seconds the colours drain until the red cushion is grey, as in an old film. Further, the door and the shelf sink into the wall until only an even grey mist is left. Then it comes back the same way. A person who steps in keeps their colour, lit with plain soft light. It starts from the room's true look with a slow fade in; it ends by fading back to true colour and then to what was on the wall. Music: none by default; the fade follows its own time. People: where a person stands, plain light.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, a tile "Fade the Room" with a picture of a room half in colour, half grey. Hover: "Your real room turns black and white, then fades away. Needs a dark room and a scan."
- No scan: the tile is greyed and says "Scan the room first", with the button to the scan, as other scan tiles do.
- First use: "lumap will show the correction and take a few photos to get it right, about 10 seconds." **Start** / **Skip** (skip gives a rougher result, said so). A bar shows the rounds.
- Too bright a room: "The room is too light for this: the projector must be the only lamp. Close the curtains and try again." (measured from the scan's black photo).
- Parts that cannot be fixed (very dark or very coloured things) are simply left; the settings say "3 things here are too dark or too coloured to fade" so the person knows it is not a fault.
- Settings: "How far" (colour / black and white / blank), "Time to fade", "Light level", "People keep their colour".
- When the drift check says the projector moved, it stops and says "The projector moved, so the light no longer fits the room" with **Re-align**.
- Use: one press puts it on the wall; one undo takes it away. Each setting is a labelled control with a spoken name, reached with Tab, and one undo step a change. Settings that matter live get a parameter address (`get_param` and `apply_patch` in crates/lumap-core/src/project/params.rs), so cues, OSC and MIDI reach them.
- Live show: it is content, so nothing of the editor reaches the projector and Blackout covers it at once. Anything that takes photos or shows test light (a correction round) is refused during a show with "Not during a show".
- No state is told by colour alone.

**Safety:** this lights the whole room and people stand in it. The level stays between 20 and 80 % and the default is 45; never full white; every change is a fade of five seconds or more, so nothing flashes. The plain light on a person is soft and low: say in the hover text "Do not look into the projector".

**Frame time:** 8 ms a frame is the target. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (set-up) given apart in the pull request; then a minute on a wall or in Wall Sim with no `frame.slow` line in the log that names it (docs/developers/logs.md). The correction picture is worked out once per scan and per setting, not per frame; a frame is one multiply per pixel plus the people's mask from the camera's worker.

**Done looks like, besides the numbers above:** the synthetic-room test (spread of brightness under a quarter, colour strength under a fifth) runs in CI; a UI test finds the tile greyed with its reason with no scan, and with a made scan presses it and finds the four settings by label; a render through `lumap render` with a made scan was looked at; docs/design/whole-room.md or docs/design/room-effects.md; CHANGELOG.md. A reviewer who did not write it (rendering).

**Split when taken:** 1. Black and white from the reflectance picture, no correction rounds (the synthetic test). 2. Blank. 3. The correction rounds with the camera. 4. People keep their colour.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-fade-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
