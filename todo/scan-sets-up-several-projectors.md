---
id: scan-sets-up-several-projectors
title: A scan sets up two or more projectors by itself: overlaps, blends, alignment, black level and matching, with every edge case handled
status: later
priority: 3
area: scan
files: [crates/lumap-vision/src/overlap.rs, crates/lumap-core/src/blend.rs, crates/lumap-core/src/project/output.rs, crates/lumap-render/src, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-14
---

The user's rule: with a camera (or several), the scan must work everything out for two, three or more projectors the way it does for one. Nobody should arrange rectangles on the Stage by the amount they overlap on the wall, or press a button to take measured blends.

Today: each projector is scanned in turn; 'Use measured blends' is a button on the scan results that sets one width per edge from the scans' camera footprints (lumap-vision overlap.rs blend_widths); Suggest blends works from Stage rectangles; blending is four edge ramps per output; no black level; colour matched by eye; tests and goldens use two outputs.

Wanted, in this order:
1. Automatic after a scan: when two or more projectors have scans, the blends are measured and applied without asking (one undo step, said in plain words on the results: 'Left and Middle overlap by 18 %: blended'), the Stage layout is arranged from the scans so it shows what the wall has, and it is redone whenever one projector is rescanned. Suggest blends stays for rooms with no camera.
2. Blend by what the wall has, not by an edge: a per-pixel blend mask per output computed from the scans (for each projector pixel, which other projectors also light that wall point, weighted by distance to each one's edge so the weights sum to one in linear light). This covers slanted and keystoned overlaps, an overlap that is wider at the top than the bottom, a corner overlap, three or four projectors on one patch, one projector wholly inside another (stacking for brightness, or a small inset), projectors of different sizes and resolutions, portrait beside landscape. Oracle and shader change together; gpu_matches_software_oracle stays green; edge ramps remain for the no-camera case.
3. One picture across the seam: a surface or room view spanning projectors lands on the same wall point from each (through the scans), so content does not double in the overlap; report the measured misalignment in pixels and warn when it is above a threshold.
4. Black level: a lift outside the overlaps so a dark frame is even (per output, measured from the camera when it can see it, else a slider with a test pattern).
5. Match: brightness, gamma and white point per output proposed from the camera (grey steps and colour through the hub's one stream; a dimmer or older projector sets the common level), as a suggestion to accept.
6. Edge cases, each with a plain message and a test: no overlap (a gap: say so, no blend, offer to leave it or shrink the picture); a sliver overlap too thin to blend; the camera sees only part of a projector or not all of them at once (scan per camera position and chain through a projector seen in both; with several cameras merge them); one projector failed or has an old scan while its neighbour is new (say which is stale, never mix silently); a projector moved (re-measure only what changed); a projector switched off or its window closed (its neighbours take back full brightness in what was the overlap, and give it back when it returns); different brightness between units; an obstacle shadowing one projector inside the overlap (the other fills it); exposure too high to measure (say so); two projectors on separate walls (no blend, no warning).
7. Tests and docs: three-in-a-row and overlapped-corner golden cases, a stacked pair, unit tests for the mask weights summing to one, UI tests that a second finished scan applies blends by itself, the manual's blending chapter rewritten around the scan.
Done: with fake cameras, scanning two and three projectors leaves blends, layout and masks set with no further click; every edge case above has a test and a message; goldens match the oracle.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scan-sets-up-several-projectors.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
