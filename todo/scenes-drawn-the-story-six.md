---
id: scenes-drawn-the-story-six
title: The six story looks are drawn by lumap instead of shown from AI-made pictures, and no name leans on a film studio
status: open
priority: 2
area: media
files: [crates/lumap-sources/src/generator/scenes_odyssey.rs, crates/lumap-core/src/project/source_types.rs]
depends: []
added: 2026-12-15
---
ghibli_workshop (Clockmaker workshop), neon_subway, paper_forest, ukiyoe_storm, stained_glass_waltz and stopmotion_village were copied from an AI tool's folder on 2026-12-09. Same choice as scenes-drawn-first-four.

How: draw each scene in code, as the other generators are, so that it moves, fills any size of surface and asks for no picture. It need not copy the old picture: keep the idea its name promises (a window with rain, a moon with gold in its cracks) and make it stronger. Judge it from stills at three times, on a tall surface and a wide one, and beside the old one: it ships only if it is at least as good to look at. Dark edges stay black, so no rectangle shows on the wall.

Never lose a show: the look names, the generator names in the project file and their parameters stay, so a show that names one opens and plays. A test opens a literal old file for each.

No people: a workshop whose clocks tick, a forest of cut paper in layers that shift as the light moves, a storm in flat waves of our own drawing, a window of coloured glass lit from behind. Where "ghibli" is in a name in the code, rename it and read the old spelling as an alias.

Done when: `assets/scenes/` holds no picture, the looks are drawn, old shows open, the test for SOURCES.md still passes, and the previews are retaken.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- The pictures: `assets/scenes/*.jpg`, listed in `assets/scenes/SOURCES.md`. A test in `crates/lumap-sources/src/generator/scenes.rs` (about line 527) reads that list and fails when a file is in the folder and not on it, or the other way round: change both together.
- The scenes that use them: `crates/lumap-sources/src/generator/scenes_odyssey.rs` (each `*_tex()` embeds one JPEG with `include_bytes!`). The four already drawn are in `crates/lumap-sources/src/generator/scenes/drawn.rs`: follow them. "scenes-drawn-first-four" is no longer on the list (done); that file is its result.
- The generator names a show file carries: `GeneratorKind` in `crates/lumap-core/src/project/`; the per-scene shape test is in `crates/lumap-sources/src/generator/wall_tests.rs`; flash safety for every generator is `generator/flash_tests.rs`.
- Where a person meets them: Design > Library, as tiles; the tile pictures and guide screenshots come from the ignored test `render_doc_screenshots` (see CLAUDE.md, "Visual changes").

## On a real bedroom wall, for each scene

- It loops with no seam (12 s today) and is never still. Dark edges are black so no rectangle shows. It fills a tall door and a wide wall alike.
- Start and end: it is a look, so a cue or the Library fades it in and out; nothing of its own is needed, but its first frame must be a fair picture of it (the tile uses it).
- Music: where the scene has something that can pulse (stars, lanterns, rain), it follows the audio pulse gently; with no music it runs on its own clock. People: none of these read the camera.
- Safety: `flash_tests.rs` must pass at speed 10 (no more than 3 flashes a second); no full white field; nothing strobes.
- Frame time: 8 ms a frame at the surface's size is the target. Measure each scene before (the JPEG version) and after with a timed loop over 300 frames in a test (no generator bench was found by grep), and write both numbers in the change. A drawn scene must not cost more than the budget because it has no picture to lean on.
- Tile: the look's name stays exactly as it is in the Library; the tile's picture is retaken from the drawn scene.

## UI/UX

No new control and no new words. A person sees the same tiles with the same names; the scenes move more and stay sharp on a large surface. An old show opens and plays with no question and no "missing media" line: the test with a literal old file per scene proves it. If a scene's drawn version is judged worse than the old picture it does not ship: say in the hand-back which were looked at, by whom, beside the old one. Guide: `docs/design/library.md` or `docs/design/looks.md` only where a scene is pictured; CHANGELOG under Changed ("Eight scenes are now drawn by lumap and no longer ship as pictures").

The rename: `GeneratorKind::GhibliWorkshop`, `ghibli_workshop_tex()` and `"ghibli_workshop"` are in `scenes_odyssey.rs` and `wall_tests.rs`; the look a person sees is already called "Clockmaker workshop" (`crates/lumap-core/src/looks/occasions.rs`). The old spelling in a show file must still load: a serde alias and a test with a literal old file.

## Split when taken

Six scenes: three and three. The workshop (with the rename) first, since it is the one whose name must change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scenes-drawn-the-story-six.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D4 (the licence of the painted scene art in assets/scenes/SOURCES.md: keep and animate the stills, or redraw in code; it must be free to use and ship).
