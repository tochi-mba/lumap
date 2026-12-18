---
id: clean-without-moving-edges
title: Cleaning the map never moves an edge
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/multicam.rs]
depends: [honest-error-on-every-reading]
added: 2026-12-15
---

The plan: Clean without moving edges.

What: Replace the 3x3 median by a rule that only ever *removes* a reading, and only on evidence.
Why: The faults listed at the end. Corners, thin frames and shelf fronts survive. Today a reading
at a step can be overwritten with one from the other side, at half confidence.
How: Keep a reading if any two neighbours in 5x5 predict it within 3 sigma plus slope. Remove it
if its chance wrong is over 5 % and nobody supports it, or if it misses stage four's line by 3
sigma. Never write a neighbour's value into it. Averaging, where a later step wants it, happens
inside one face only. Same rule in `multicam.rs`, which calls the same filter.
Files: `correspondence.rs` (`median_filter` becomes `drop_unsupported`), `scan/data.rs`,
`scan/multicam.rs`.
Needs: `honest-error-on-every-reading`; better with stage four's rule. Gives clean steps to
`a-step-is-placed-by-its-shares` and stage five.
Risk and fallback: more lone misreads get through: `invert`'s block vote still stands, and the
bench counts them.
Done when: a synthetic bar 3 camera px wide keeps 90 % of its correct readings (measure today's
share first), with no more wrong ones. On the wall: a thin frame shows up as its own strip.
Size: small. Value: 3. Sure: 4.

The faults:

- **Cleaning moves edges [code].** `median_filter` replaces a reading that is over 4 projector px
  from the middle value of its 3x3 neighbours *by that middle value*, and deletes those with under
  5 readings around. Corners and thin things are exactly those.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-clean-without-moving-edges.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
