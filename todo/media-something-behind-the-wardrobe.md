---
id: media-something-behind-the-wardrobe
title: Project Media: Something is behind the wardrobe, any picture peeks round your real furniture
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/depth.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

The smallest of this group, so it is the one that proves Bring it to life.

Pitch: Pick any picture and it hides behind your real furniture, peeks round the edge, and ducks
when you move.

The moment: You catch it looking at you, you turn your head, and it is gone. It comes back
somewhere else.

How it works: The scan knows the upright edges where furniture stands in front of the wall. The
cut-out is drawn on the wall side only, so the real edge slices it. It slides out a third of the
way, looks, and goes back. Movement in the room makes it duck. The second thing you notice: if
everyone stays still for three minutes it comes right out and tiptoes to the next hiding place. No
camera: it keeps its own time. No scan: it peeks over the edges of the chosen surface. Music: it
bobs on the beat. Kept: only where your picture is on the disk.

Settings: Shyness 0 to 100 % (60); Size 5 to 60 % of the wall's height (25); Every 5 to 120
seconds (20); Hiding places: all, or the ones I tick (all).

Built from: `steps_proj` and `relief` in `crates/lumap-vision/src/room_fields/mod.rs`,
`crates/lumap-vision/src/depth.rs`, `RoomMotion`, the shared `cutout.rs`.

Hard part: From the side there can be a strip of bare wall between the furniture and the picture.
Use only edges with a thin shadow strip beside them, and never let the picture stop short of the
edge. With a late phone camera it reacts late, so make it look startled.

Done when: a render shows not one lit pixel on the furniture side; a test shows it gone within
half a second of movement being reported.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-media-something-behind-the-wardrobe.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
