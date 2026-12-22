---
id: light-gallery-night
title: Light: Gallery Night, museum spotlights on your own things, each with a label
status: open
priority: 2
area: library
files: [crates/lumap-session/src/scan/text_bands.rs, crates/lumap-core/src/ambient/zones.rs, crates/lumap-sources/src/widget/words.rs, crates/lumap-sources/src/live_input/os.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---
Kind: scenery. Goes on: several surfaces (the objects you mapped), through the whole projector.

Pitch: The room goes dark and museum spotlights come up on your own things one by one, each with a
small label beside it.

The moment: A neat card next to the toaster reads "Object, 2019. Steel, crumbs. On loan from the
kitchen."

How it works: Each mapped object gets a warm scallop of light from above, as from a picture lamp,
and plain white light on itself so its real colours show. The spotlight moves on every 20 seconds
or at the controller's button, with the others left at a low glow. The label sits on the nearest
sharp, even piece of wall. You type labels; until you do, it picks from 30 deadpan lines that ship
with lumap. The second thing to notice: ask for it and the companion's voice reads the card like
an audio guide. No scan: labels sit just right of each surface. Nobody there: it tours by itself.

Settings: `Stay on each` (5 s to always all, default 20 s); `Labels` (off / mine / deadpan,
default deadpan); `Others dimmed to` (0 to 60 %, default 12); `Lamp` (warm / neutral, default
warm).

Built from: surfaces in project order; `find` and `on_surface` (there is no `suggest_text_bands`) in
`crates/lumap-session/src/scan/text_bands.rs`; `lay_out` in
`crates/lumap-core/src/ambient/zones.rs`; Inter through
`crates/lumap-sources/src/widget/words.rs`; `speak_text` in
`crates/lumap-sources/src/live_input/os.rs`.

Hard part: Label text small enough to look like a label is too small for a soft projector. Never
go under the size from Last Line You Can Read (or 28 px), keep it to two short lines, and drop the
label where no sharp place is within reach rather than show mush.

Done when: the demo show with three surfaces renders three scallops and three labels that overlap
no surface; on the rig, guests walk along it reading.

Size: medium. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** text places in crates/lumap-session/src/scan/text_bands.rs (`find`, `on_surface`, `readability`; a function named `suggest_text_bands` was not found by grep), `lay_out` in crates/lumap-core/src/ambient/zones.rs, the fonts through crates/lumap-sources/src/widget/words.rs, the speech launcher in crates/lumap-sources/src/live_input/os.rs (a function named `speak_text` was not found by grep: look for the TTS launcher there). "Last Line You Can Read" was not found by grep in crates/. The Light tiles are drawn by `render_light_tiles` in crates/lumap-app/src/editor/panels/steps/content_drop.rs (`Tile::LastLight`, `Tile::BorrowColour` and `Tile::HiddenStrip` in panels/steps/content.rs are the models); a tile built as a `RoomEffect` (crates/lumap-core/src/project/camera.rs) also needs its drawing in `OWN` in panels/steps/room_previews.rs. UI tests for these live in crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs and content_tests.rs.

**On the wall:** the room dark. One object at a time in a warm, soft-edged scallop of light from above, its own colours showing, the others at a low glow. Beside it a small cream card with two short lines in dark type. Every 20 seconds the light moves to the next thing with a two-second crossfade. It starts with all objects at a low glow and the first light coming up; it ends with the lights going down together. Music: none by default. People: the controller's button moves to the next; with nobody there it tours by itself.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, a tile "Gallery Night" with a picture of one lit object and a small card. Hover: "Museum spotlights on your own things, each with a label."
- It needs mapped objects: with fewer than two surfaces the tile says "Map two or more things first" with the way to the Surfaces tab.
- Labels: in the look's settings, a list of the surfaces by name, each with a text field "Label for the toaster" (two lines, about 40 letters; a counter says how many are left). Empty fields show the deadpan line it will use, in grey, so the person sees what guests will read.
- The 30 lines that ship are harmless and plain (no names, nothing about a person). Somebody who wants none picks "Labels: off".
- Where no sharp, even place is near an object the label is left out, and the list says "No good place for a label here" beside that surface.
- The audio guide: "Read the cards aloud" is off by default; it uses the companion's voice and says so. No voice installed: the box is greyed with "No voice on this computer".
- Settings: "Stay on each", "Labels", "Others dimmed to", "Lamp".
- Phone remote: **Next** on the show tab moves the spotlight, if a cue or a button can be bound to it.
- Use: one press puts it on the wall; one undo takes it away. Each setting is a labelled control with a spoken name, reached with Tab, and one undo step a change. Settings that matter live get a parameter address (`get_param` and `apply_patch` in crates/lumap-core/src/project/params.rs), so cues, OSC and MIDI reach them.
- Live show: it is content, so nothing of the editor reaches the projector and Blackout covers it at once. Anything that takes photos or shows test light (a correction round) is refused during a show with "Not during a show".
- No state is told by colour alone.

**Safety:** warm light on things, never full white; changes are two-second fades; text is cream on dark, not white at full level; nothing is aimed at seats.

**Frame time:** 8 ms a frame is the target. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (set-up) given apart in the pull request; then a minute on a wall or in Wall Sim with no `frame.slow` line in the log that names it (docs/developers/logs.md). Scallops and cards are baked; only the crossfade moves.

**Done looks like, besides the demo render:** a test renders the demo show's three surfaces through `lumap render` and finds three scallops and three labels that overlap no surface, and no label smaller than 28 px; a UI test types a label by the field's name and finds it in the render; a looked-at picture; docs/design/library.md; CHANGELOG.md.

**Split when taken:** 1. The scallops and the tour. 2. The labels, typed and deadpan, and their places. 3. Reading the cards aloud.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/ambient/room-lamp.md` -- Room Lamp behavior.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-gallery-night.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 4: suggest_text_bands does not exist; the functions are find and on_surface in crates/lumap-session/src/scan/text_bands.rs. Reworded.
