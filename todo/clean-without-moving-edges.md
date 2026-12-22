---
id: clean-without-moving-edges
title: Cleaning the map never moves an edge
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/multicam.rs]
depends: [one-sided-stripe-pair-gets-its-true-exposure]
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
Needs: the error of a reading (built, ADR 0013; nothing builds on it before the bench passes: `one-sided-stripe-pair-gets-its-true-exposure`); better with stage four's rule. Gives clean steps to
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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `median_filter` is in
`crates/lumap-vision/src/correspondence.rs` (about line 356); its callers are in
`crates/lumap-session/src/scan/data.rs` and `scan/multicam.rs`; the bench is
`crates/lumap-vision/src/scan_bench/`. `a-step-is-placed-by-its-shares` uses the result and
is not in `depends` (it waits on this, not the other way).

Done looks like, added: measure today's share for the 3 px bar first, in a test, and write
both numbers in the pull request. A test proves the rule never writes: for every reading
that survives, its value equals the value before. The bench's count of wrong readings is
not higher than today's. One test runs a saved scan through the session's own loading path,
so the filter that ships is the one tested. Old scans load the same or better; nothing
saved changes format.

No new UI. What a person sees: after a scan, a thin frame or a shelf's front shows up as
its own strip instead of being smeared into the wall, and corners are not rounded off. If
more lone wrong readings get through, they would show as stray specks in the scan's
picture: look at the scan picture of the bench room before and after and say what was
seen. Docs: one line in `docs/rig/scan-details.md` if it describes the cleaning today;
CHANGELOG under Changed.

Size: small, one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-clean-without-moving-edges.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
