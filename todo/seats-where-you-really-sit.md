---
id: seats-where-you-really-sit
title: Depth tricks aim at where you really sit
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-core/src/illusion.rs, crates/lumap-sources/src/illusion.rs, crates/lumap-app/src/editor/panels/steps/pet_illusion_ui.rs]
depends: [depth-from-one-scan]
added: 2026-12-15
---

tool-where-you-sit is the tool a person uses; this is how it finds the seats by itself.

What is wrong: **Seats are made up when the photo has no map.** *Proved.*
`viewpoint_from_walkaround_spot` reads four points. If one is missing it silently uses "you see
the wall exactly as the projector does" (`walkaround_ui.rs:537`). That is every seat in a new
place, and it is not corrected when the spot is scanned later.

The plan: Seats from where you really sit.

**What:** hold the phone at your eyes on the sofa for a second. That is your seat, with its true
place.
**Why you would notice:** the hole in the wall really looks like a hole from there, also across a
corner.
**How:** one tag look gives the eye's place in the room. Store it in the viewpoint as an optional
`eye: [x, y, z]`, in picture widths. `illusion.rs` uses that distance and angle instead of its
fixed 1.2 view heights (`EYE`, line 35), and draws on the solved planes instead of one flat wall.
Keep pairs from all over the picture, not four. A seat without a map offers **Finish this seat**,
never a made-up square. An illusion with depth is right for one eye place only, so its card says
"Looks best from: Sofa".
**Files:** `lumap-core/src/illusion.rs`, `lumap-sources/src/illusion.rs`,
`lumap-app/src/editor/panels/scan/walkaround_ui.rs`, `panels/steps/pet_illusion_ui.rs`.
**Needs:** `tags-while-you-carry-the-camera`; `planes-with-three-numbers` for corners of the room.
**Risk and fallback:** old seats keep working as they do.
**Done when:** drawn on a synthetic corner and photographed from the seat, the box hole's edges
are within 2 camera px of the true ones, and from 60 cm to the side they are not (so the test can
tell). On the wall: a straight line across a corner looks straight from the sofa.
**Size:** medium. **Value** 4. **Sure** 4.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-seats-where-you-really-sit.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
