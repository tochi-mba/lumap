---
id: light-soft-box
title: Light: Soft Box, the wall is a big soft lamp for calls and photos
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/room_light.rs, crates/lumap-core/src/levels.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: scenery you can use. Goes on: one surface or the whole projector.

Pitch: The wall in front of you becomes a large soft lamp that makes your face look good on a call
or in a photo.

The moment: Look at the photo closely and there is a little window reflected in each eye.

How it works: A big soft-edged patch of white, with a shape that shows as the sparkle in the eyes:
a window, a ring or a heart. You face the wall and the light comes back off it, so nobody looks
into the projector. It matches the colour of your real lamps, read from the scan's photo with the
projector dark, so the face does not look blue against an orange room. One side can be brighter,
as a photographer would set it. A button gives a three-second closing ring for a timed photo. No
scan: you set the warmth yourself.

Settings: `Warmth` (match the room, or 2700 to 6500 K, default match); `Level` (10 to 100 %,
default 60); `Brighter side` (left / even / right, default slightly left); `Shape` (window / ring
/ heart, default window).

Built from: the `Solid` source with the new soft edge; `ScanData::photo` and `black`;
`crates/lumap-sources/src/room_light.rs`; the levels work in `crates/lumap-core/src/levels.rs`, so
a white door does not glare beside a darker wall.

Hard part: A person who faces the projector is dazzled. The tile shows a one-line picture of where
to sit, and with a camera on, light that would fall on a person is taken out.

Done when: the render's edge falls to black with no step over 2 %, warmth values match a table of
known lamp colours, and before and after photos on the rig show the difference.

Size: small. Wow: 3.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-sources/src/room_light.rs, crates/lumap-core/src/levels.rs, the `Solid` source with its soft edge (`Tile::White` in crates/lumap-app/src/editor/panels/steps/content.rs is "Plain white light (3000 K, 15 % soft edge)"). The Light tiles are drawn by `render_light_tiles` in crates/lumap-app/src/editor/panels/steps/content_drop.rs (`Tile::LastLight`, `Tile::BorrowColour` and `Tile::HiddenStrip` in panels/steps/content.rs are the models); a tile built as a `RoomEffect` (crates/lumap-core/src/project/camera.rs) also needs its drawing in `OWN` in panels/steps/room_previews.rs. UI tests for these live in crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs and content_tests.rs.

**On the wall:** one large soft-edged patch of white on the wall in front of the person, shaped like a window with a cross bar (or a ring, or a heart), brighter on one side. The light that comes back off the wall lights the face. It starts with a one-second fade up; it stays until taken away, with a one-second fade down. Music: none, ever. People: with a camera on, the part of the patch that would fall on a person standing in the beam is taken out.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, a tile "Soft Box" with a picture of a soft window of light. Hover: "A big soft lamp for calls and photos. Sit facing the wall."
- A one-line picture in its settings shows where to sit: the person faces the wall, the projector is behind or beside them. Under it: "Face the wall, not the projector."
- Settings: "Warmth" (match the room, or 2700 to 6500 K), "Level", "Brighter side" (left / even / right), "Shape" (window / ring / heart).
- "Match the room" needs a scan: without one it is greyed with "Scan the room and lumap can match your lamps" and the slider is used.
- **Photo in 3** is a button (and a key while the settings have focus): a ring closes over three seconds, then the light holds steady for a second for the photo. It does not flash like a camera's flash.
- Phone remote: **Photo in 3** on the show tab, so the person holding the phone can start it.
- Use: one press puts it on the wall; one undo takes it away. Each setting is a labelled control with a spoken name, reached with Tab, and one undo step a change. Settings that matter live get a parameter address (`get_param` and `apply_patch` in crates/lumap-core/src/project/params.rs), so cues, OSC and MIDI reach them.
- Live show: it is content, so nothing of the editor reaches the projector and Blackout covers it at once. Anything that takes photos or shows test light (a correction round) is refused during a show with "Not during a show".
- No state is told by colour alone.

**Safety:** this is the one tile whose purpose is bright white, so it needs its own limits: the level starts at 60 %, and 100 % of level is still held under full white (say what the cap is in the code and test it); it is aimed at a wall, and the settings and the hover text both say not to face the projector; the closing ring is a slow sweep, nothing flashes.

**Frame time:** 8 ms a frame is the target. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (set-up) given apart in the pull request; then a minute on a wall or in Wall Sim with no `frame.slow` line in the log that names it (docs/developers/logs.md). A baked patch; a new frame only when a setting or the mask changes.

**Done looks like, besides the edge and warmth tests above:** a UI test presses the tile, finds the four settings by label and presses **Photo in 3**; a test that the patch never reaches full white at any setting; a looked-at before and after photo from the rig, or "not looked at on the rig" said plainly; docs/design/library.md; CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-soft-box.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
