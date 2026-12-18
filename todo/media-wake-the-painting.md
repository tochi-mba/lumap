---
id: media-wake-the-painting
title: Project Media: Wake the painting, the real picture on your wall starts to move
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/wand.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: The real picture or poster already on your wall starts to move.

The moment: The printed sea in your own frame swells, slowly, and it is still paper when you walk
up and touch it.

How it works: Click the real picture in the wall photo. The scan has its image. lumap lights it
softly, exactly to its frame, and adds only the change in brightness between the image and a copy
moved by a few pixels. The eye gives that motion to the print (published as Deformation Lamps, see
`any-angle.md`, 4.2), and it works from every seat. Colour picks the motion: blue flows, green
sways, orange flickers, the rest breathes. The second thing you notice: every few minutes one
ripple crosses it, as if it were cloth. Music adds a ripple on the bar. No people needed; with no
scan it cannot run and says so. Kept: nothing new, only the scan's own photo.

Settings: Motion: auto, breathe, sway, flow, flicker (auto); Amount 1 to 6 px (3); Speed 0.25 to 2
(1); Hold still when someone moves (off).

Built from: `ScanData::photo`, `pick` in `crates/lumap-vision/src/wand.rs`,
`crates/lumap-vision/src/closeup/` for a sharper look, `crates/lumap-vision/src/align/`.

Hard part: It must sit within about 2 px of the print. Run the existing close-up and alignment
check on that one surface first. Glass reflects: if the scan saw glare there, say so. If the photo
is blurred, move only its large shapes.

Done when: a test shows the average light over one cycle is steady within 5 % and black outside
the frame; on the rig someone who was not told says it moves, from 3 m.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-wake-the-painting.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
