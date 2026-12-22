---
id: light-try-a-paint
title: Light: Try a Paint, see your wall in a new colour before you buy it
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/screen.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [what-the-wall-gives-back]
added: 2026-12-15
---

Kind: scenery you can use. Goes on: the main wall, with the whole projector behind it (needs a
scan).

Pitch: Your wall is deep green, the door frame and light switch are still white, and you have not
bought any paint.

The moment: It stops looking like green light and starts looking like a green wall.

How it works: The trick is what is left alone. Everything that is not the wall (doors, switch,
frames, furniture) gets plain white light at the same level; only the wall gets the paint's
colour, divided by what the wall already reflects. Because the trim is white, the eye reads the
rest as paint. Split the wall and compare two colours side by side, and switch the pretend light
between daylight and evening lamp to see the colour change as paint does. No scan: it tints a
surface and says that the trim cannot be kept.

Settings: `Paint` (a chart of 48 plain-named colours, or pick any); `Compare with` (nothing or a
second paint, default nothing); `Light in the room` (day 6000 K / evening 2700 K, default
evening); `Light level` (30 to 100 %, default 70).

Built from: the main flat wall in `crates/lumap-vision/src/screen.rs` (`Wall`);
`ScanData::off_wall` and `photo`; `RoomFields::clutter_keep`; surfaces that the user has already
mapped count as trim.

Hard part: A projector cannot make a wall paler than it is, and the line between paint and trim
must be clean. Grey out colours the wall cannot reach and say why; snap the mask to the scan's
edges (`SnapIndex`) and leave 3 px of dark between, as a painter's line.

Done when: on the synthetic room with a white box on a cream wall, the camera reads the chosen
colour on the wall within a small error and the box stays neutral; on the rig, someone asks what
colour it was before.

Size: medium (large without Fade the Room's reflectance work). Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** `Wall` in crates/lumap-vision/src/screen.rs, `SnapIndex` in crates/lumap-vision/src/snap.rs, `clutter_keep` in crates/lumap-vision/src/room_fields/mod.rs. It waits for todo/what-the-wall-gives-back.md, the same reflectance picture that todo/light-fade-the-room.md and todo/hide-the-walls-own-pattern.md need: build that once. The Light tiles are drawn by `render_light_tiles` in crates/lumap-app/src/editor/panels/steps/content_drop.rs (`Tile::LastLight`, `Tile::BorrowColour` and `Tile::HiddenStrip` in panels/steps/content.rs are the models); a tile built as a `RoomEffect` (crates/lumap-core/src/project/camera.rs) also needs its drawing in `OWN` in panels/steps/room_previews.rs. UI tests for these live in crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs and content_tests.rs.

**On the wall:** the wall in the chosen colour, even from edge to edge; the door frame, the switch and the furniture in plain white light at the same level, with a thin dark line between, as a painter leaves. Split in two, the left half is one colour and the right another. It starts with a two-second fade from the real wall to the painted one, so the change is seen; it ends the same way back. Music: none. People: none; it is a still picture.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, a tile "Try a Paint" with a picture of a wall half green. Hover: "See your wall in a new colour before you buy it. Needs a scan."
- No scan: the tile still works on one surface and says "Without a scan lumap cannot keep the door and frames white".
- The chart: 48 swatches, each with a plain name under it ("Deep green", "Warm grey"), so a colour is never told by its patch alone; **Pick any colour** opens the colour picker. A swatch the wall cannot reach is shown struck through with "This wall is too dark for so pale a colour".
- "Compare with": a second swatch; the split's place can be dragged.
- "Light in the room": day / evening, with the numbers (6000 K / 2700 K) for those who want them. "Light level".
- Honest words in the settings: "A projector's colour is a guide, not a promise. Check a real sample before you buy."
- The chosen colours are shown as a name and a code that can be copied (hex), so the person can take it to a shop.
- When the projector moved: "The projector moved, so the paint no longer fits the wall" with **Re-align**.
- Use: one press puts it on the wall; one undo takes it away. Each setting is a labelled control with a spoken name, reached with Tab, and one undo step a change. Settings that matter live get a parameter address (`get_param` and `apply_patch` in crates/lumap-core/src/project/params.rs), so cues, OSC and MIDI reach them.
- Live show: it is content, so nothing of the editor reaches the projector and Blackout covers it at once. Anything that takes photos or shows test light (a correction round) is refused during a show with "Not during a show".
- No state is told by colour alone.

**Safety:** a still picture: nothing flashes. The trim's white light is held at the wall's level, never full white.

**Frame time:** 8 ms a frame is the target. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (set-up) given apart in the pull request; then a minute on a wall or in Wall Sim with no `frame.slow` line in the log that names it (docs/developers/logs.md). The mask and the colour picture are worked out when a setting changes; a frame is a still.

**Done looks like, besides the synthetic room:** the synthetic test (a white box on a cream wall: the camera reads the chosen colour on the wall within the stated error, the box stays neutral) in CI; a UI test presses the tile with a made scan, picks a swatch by its name and finds the unreachable ones struck through; a looked-at render; docs/design/library.md; CHANGELOG.md. A reviewer who did not write it (rendering).

**Split when taken:** 1. One colour on the wall with white trim and the painter's line. 2. The chart, unreachable colours and the copied code. 3. Compare two, and day against evening.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-try-a-paint.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
