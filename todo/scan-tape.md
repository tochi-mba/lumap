---
id: scan-tape
title: A scan can keep its photos, so a new version can be tried on a real room again
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/workers.rs]
depends: []
added: 2026-12-15
---

Small. Two saved sets of stripe photos are all the evidence there is for half of this pipeline:
get more early. Off by default, on this computer only, deleted with one button.

The plan: Scan tape: keep the photos, replay the pipeline.

What: On request, keep every photo of a scan with the pattern shown and the time, and run the
whole pipeline on it again later.
Why: Today the stripe photos are thrown away after decoding, so no change can be tried on a real
camera's picture without the rig. The simulator also needs a real yardstick.
How: the folder `<show>.scan/<projector>/tape/` with each photo and `tape.toml` (pattern, time
since shown, frames used). Size: a saved 1280x720 photo is 0.6 to 0.7 MB, so 46 photos are about
30 MB. `cargo xtask scan-bench --tape <folder>` prints the table. Truth without a ruler: scan the
same untouched scene twice and compare, and fit from half of the photos and test on the other
half.
**Privacy:** off by default, stays on this computer, deleted with one button, never in the
repository. For CI, film a set-up made for the purpose (boxes, a frame, a lamp, plain background),
no home and no people; putting even that in the repository is the owner's decision. Until then CI
uses synthetic rooms only, and real tapes run on the owner's computer.
Files: new `crates/lumap-session/src/scan/tape.rs`; `session_tick.rs`, `workers.rs`; `xtask`.
Needs: nothing; best with `scan-bench`. Risk and fallback: disk space: warn under `scan-bench` GB
free.
Done when: a tape of a synthetic scan replays to the same surfaces bit for bit. Three real tapes
give a table row each.
Size: small. Value: 4. Sure: 5.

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
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
