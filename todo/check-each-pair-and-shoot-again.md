---
id: check-each-pair-and-shoot-again
title: A pair spoiled by a person or a nudge is taken again at once
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/shift.rs, crates/lumap-session/src/scan/checks.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/story.rs]
depends: []
added: 2026-12-15
---

The plan: Check each pair and shoot it again at once.

What: After each pair, test that pattern plus inverse still equals white plus black, and repeat
the pair if it does not.
Why: A late frame, a person walking by, a lamp switched on or a nudged phone spoils one pair and
is found only after the decode, or never. A repeat costs about 5 s now and a second visit later.
How: With the gains of `one-exposure-for-all-photos`, compute e(x) = (P/g + Q/h) / S - 1 on the
thumbnail. Then:
- e high or low over a compact blob: something moved there; repeat the pair.
- e of both signs along strong edges: the camera moved. Measure with `shift.rs`. Under 1 px carry
  on, up to 4 px correct the later photos, more than that start the stripes over.
- e shaped like the previous pattern: the photo was late; repeat it and wait longer for the rest.
- e smooth and growing over several pairs: daylight; take black and white again and use the
  nearest in time. Two repeats per pair at most, eight per scan. The closing white and black are
  compared with the first in the same way.
Files: new `crates/lumap-session/src/scan/verify.rs`; `checks.rs` (`late_pair` becomes one of its
cases), `session_tick.rs`, `story.rs` (says why it repeats).
Needs: `one-exposure-for-all-photos`. Gives the next stage a list of suspect pairs.
Risk and fallback: the normal spread was 1.5 to 6 %, so the alarm starts at 15 % over at least 2 %
of the lit view. If over a third of the pairs fail, the rule does not hold for this camera: switch
it off for the scan, say so in the log, and go on as today.
Done when: in the studio, a blob in one pair, a 2 px nudge at pair 12 and one late photo are each
found and named, with no false alarm in 20 clean runs. On the wall: walking through the light once
during a scan leaves no hole.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-daylight.md` -- bright-room / direct-light scan behavior.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-check-each-pair-and-shoot-again.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
