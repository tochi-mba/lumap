---
id: light-lantern
title: Light: Lantern, tilt the controller and a pool of lamplight crosses the wall
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-session/src/state/pad_motion.rs, crates/lumap-vision/src/spots.rs, crates/lumap-core/src/presence.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: scenery. Goes on: the whole projector (best with a scan).

Pitch: A pool of warm lamplight moves over the dark wall as you tilt the controller, and the real
shelf, door frame and vase throw long shadows that swing as it passes.

The moment: You carry the light past your own vase and its shadow stretches away across the wall.

How it works: One lamp with a place, a height off the wall and a flame's small unsteadiness (under
2 changes a second, under 10 %). Every spot is brighter the nearer it is and the more it faces the
lamp, from the scan's relief. Between the lamp and each spot it walks a line over the relief, and
anything taller than the line leaves that spot dark, softer the further the shadow falls. The
controller's tilt or stick moves it, or a phone torch the camera follows, or the mouse. Let go and
it stays where you put it: that is your reading light. After ten minutes with nobody moving it
sinks slowly to nothing, and any movement brings it back. No scan: a pool of lamplight with no
shadows. Nobody there: it drifts along the ledges as if someone were looking for something.

Settings: `Flame` (lantern / candle / steady lamp, default lantern); `Size of the pool` (10 to 60
% of the picture, default 28); `Falls asleep after` (off, 5 to 60 min, default 10); `Shadow
length` (0 to 100 %, default 60).

Built from: `RoomFields::relief`, `relief_grad`, `steps_proj` and `clutter_keep`; the moving lamp
already inside `crates/lumap-vision/src/room_fx/topography.rs`; pad motion in
`crates/lumap-session/src/state/pad_motion.rs`; torch following in
`crates/lumap-vision/src/spots.rs`; `crates/lumap-core/src/presence.rs` for the falling asleep.

Hard part: The scan's relief is rough, and rough relief makes dirty, crawling shadows. Cast
shadows only from the depth steps the scan is sure of and from objects mapped as surfaces, treated
as flat cut-outs with one height each. Work the shadows out at 320 by 180 and scale up.

Done when: with one box in the relief, the shadow is on the far side from the lamp at four lamp
places in a test, longer when the lamp is lower; a frame takes under 8 ms on the laptop.

Size: medium. Wow: 5.

Note (2026-12-15, angry-hermann): The shading exists: virtual_light_shade in crates/lumap-vision/src/depth.rs, tested and not used, and ScanData::room3d() gives the room in three dimensions from two cameras' scans, without a scale. So the lamp's place is a share of the picture's width, not metres, and where the depth is not known the tile says why (Room3d::says). Test that the lit side of a box follows the lamp.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** `virtual_light_shade` in crates/lumap-vision/src/depth.rs (the note below says it is tested and unused), the moving lamp in crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-session/src/state/pad_motion.rs, crates/lumap-vision/src/spots.rs, crates/lumap-core/src/presence.rs. todo/game-lamp-games.md wants to use this light: build it so a game can set the lamp's place. The Light tiles are drawn by `render_light_tiles` in crates/lumap-app/src/editor/panels/steps/content_drop.rs (`Tile::LastLight`, `Tile::BorrowColour` and `Tile::HiddenStrip` in panels/steps/content.rs are the models); a tile built as a `RoomEffect` (crates/lumap-core/src/project/camera.rs) also needs its drawing in `OWN` in panels/steps/room_previews.rs. UI tests for these live in crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs and content_tests.rs.

**On the wall:** a dark room and one pool of warm light, about a quarter of the picture wide, brightest in its middle and gone at its edge. As it moves, the shelf, the door frame and the vase throw long soft shadows that swing away from it. It wavers a little, like a flame. It starts by glowing up over two seconds where it was last left (or in the middle); after ten minutes with nobody moving it, it sinks to nothing over a minute; any movement brings it back. Music: none. People: the controller's tilt or stick, a phone's torch, or the mouse.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, a tile "Lantern" with a picture of a pool of light and one long shadow. Hover: "Carry a lamp over your wall with the controller. Real things throw shadows."
- Moving it: said in the look's settings in one line that fits what is there: "Tilt the controller, or drag here with the mouse" (a small picture of the wall to drag on); with a camera, "or point a phone's torch at the wall".
- No scan: it works, without shadows, and says once "Scan the room and real things will throw shadows". Depth not known: the settings say why in the words `Room3d` already has ("Drawn flat: depth needs the wall scanned from two places.").
- No controller: nothing is greyed; the mouse and the phone still move it.
- Settings: "Flame" (lantern / candle / steady lamp), "Size of the pool", "Falls asleep after", "Shadow length".
- Experts: the lamp's place as two parameter addresses (across and up, 0 to 1), so a cue or OSC can carry it.
- Phone remote: a pad on the show tab to drag the lamp, for the owner and the room phone, if the remote can already carry a two-axis control; else leave the phone out and say so in the pull request.
- Use: one press puts it on the wall; one undo takes it away. Each setting is a labelled control with a spoken name, reached with Tab, and one undo step a change. Settings that matter live get a parameter address (`get_param` and `apply_patch` in crates/lumap-core/src/project/params.rs), so cues, OSC and MIDI reach them.
- Live show: it is content, so nothing of the editor reaches the projector and Blackout covers it at once. Anything that takes photos or shows test light (a correction round) is refused during a show with "Not during a show".
- No state is told by colour alone.

**Safety:** warm and soft-edged, never full white; the flame's wavering is under 2 changes a second and under 10 % (the to-do's own numbers), so it cannot read as flashing; it is a reading light on a wall, not aimed at eyes.

**Frame time:** 8 ms a frame is the target. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (set-up) given apart in the pull request; then a minute on a wall or in Wall Sim with no `frame.slow` line in the log that names it (docs/developers/logs.md). The to-do's own test is "a frame takes under 8 ms on the laptop": shadows are worked out at 320 by 180 and scaled up; measure with the lamp moving every frame, which is the worst case.

**Done looks like, besides the box test above:** the shadow test at four lamp places; a UI test presses the tile, finds the four settings by label and drags the lamp by the mouse path; the falling asleep tested with a fake clock; a looked-at render with one box; docs/design/library.md; CHANGELOG.md.

**Split when taken:** 1. The pool, the flame and the falling asleep, moved by mouse and controller (no shadows). 2. Shadows from the sure depth steps and mapped surfaces. 3. The phone's torch.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-lantern.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
