---
id: hold-the-picture-still
title: The camera's sliding picture is measured and taken out
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/shift.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-15
---

Rests on two saved scans: try it on two new tapes before building on the numbers.

The plan: Hold the picture still.

What: Measure how the camera's picture slid in each pair, as a slowly changing field over the
picture, and undo it before reading.
Why: The faults listed at the end, the first limit in both scans whose photos were kept. Taking
out the slide that neighbouring rows show brought the error of one stripe edge (68 % of them) from
0.54 to 0.29 and 0.45 to 0.26 camera px in `room.scan`, and from 0.71 to 0.18 and 0.42 to 0.19 in
`dream.scan` [real]. With some ten edges to a reading I expect 0.1 camera px, 0.3 projector px
[guess].
How:
1. Unknown: for pair `k` a smooth field `d_k(x, y)` on nodes 64 camera px apart, two numbers a
   node, bilinear between.
2. Evidence A, stripe edges. Where `o_k = 0`, the projector place is known exactly. The map from
   *all other* pairs says where that point should be. The gap gives `d_k` along the direction in
   which the projector coordinate grows, and that is the only direction that matters for that
   pair.
3. Evidence B, the room. `P_k/g + Q_k/h` shows no stripes and must look like `white + black`. A
   least-squares shift on the gradient (as in `shift.rs`, but per node) gives both directions
   where there is texture.
4. Solve all nodes of a pair together: robust weights (Tukey), a price on bending between nodes,
   zero where nothing is known. Then read again (`read-the-greys`) and repeat; two rounds should
   do [guess].
5. Tie everything to the frame of the **white photo**, because outlines are traced there.
6. Split a pair into two fields (pattern and inverse) only if B shows over 0.2 px between them.

Files: new `crates/lumap-vision/src/steady.rs`; `shift.rs` (the finer step); `graycode.rs`;
`scan/workers.rs`; the size of each field in `scan.toml` (`data.rs`).
Needs: `read-the-greys` (done) in a loop, stage one's gains. Gives stages five and eight aligned sums for
their clean photo: **one shift for the whole picture is not enough** (it did not lower the error).
Risk and fallback: a real fold or step taken for a slide: use only points at least 8 camera px
from a jump, and judge by pairs left out of the fit. If the left-out error does not fall by 10 %,
use no field and say so. Steady cameras should get a field near zero.
Done when: on the bench, with a smooth random slide of 0.45 camera px a pair, under 0.15 remains,
and a scan with no slide changes by under 0.02. On the saved photos: edges of the same pair no
longer err together (correlation under 0.2, today +0.5 to +0.8). On the wall: scanning the same
still room twice puts a side in the same place within 1 projector px.
Size: medium. Value: 5. Sure: 4.

The faults:

- **The picture slides between photos [real].** In `room.scan` and `dream.scan` I placed the
  points where a stripe photo equals its inverse. Those points do not depend on the camera's
  brightness curve. Each was off by 0.50 to 0.64 camera px (rms) from the smooth surface, **at
  every stripe width**, so it is not blur or noise. Neighbouring rows err together (correlation
  0.72 to 0.94 over 5 rows, 0.61 over 24). Two edges of the *same* pair err together (+0.51 to
  +0.79); edges of *different* pairs do not (-0.26 to -0.29). Neighbouring rising and falling
  edges move the same way, so it is not exposure. Parts of the room the projector hardly reaches
  moved too, by up to half a camera px, though that check is noisy: it agrees for the 8 and 16 px
  pairs and not for the 32 px one. One shift for the whole picture did not help; a local one did.
  Stabilisation or video compression would look like this. Which one it is I cannot tell. **It is
  not in every scan**: the scatter of 0.1 camera px in the `xmas` map leaves little room for it
  there.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** while lumap scans, the phone's picture slides by about half a pixel from one photo to the next (stabilisation or the video codec). That is the biggest error in two of the saved scans. Measure the slide for every photo pair and take it out before reading the stripes.

**Where it lives:** crates/lumap-vision/src/shift.rs, graycode.rs, crates/lumap-session/src/scan/workers.rs and scan/data.rs; `steady.rs` does not exist. `read-the-greys` is no longer on the list; crates/lumap-vision/src/graycode_softread.rs looks like its result. The bench is crates/lumap-vision/examples/scan_bench.rs.

**UI/UX:** no new control and no new step in a scan.
- What a person notices: outlines land where the real edges are, and scanning the same still room twice gives the same sides.
- The scan must not take noticeably longer: measure the scan's working time before and after on the bench and give both; over 2 s more needs a word in the progress line ("Steadying the picture").
- When the field is not used (the left-out pairs did not get 10 % better), the scan's details say one line: "The camera's picture was steady: nothing to correct" or "The picture slid, but lumap could not measure it safely". That line is for the curious and for a helper; it is not a warning.
- Nothing changes during a live show.

**Done looks like, besides the numbers above:** the bench test with a smooth random slide (under 0.15 camera px left) and the no-slide test (under 0.02 changed) run in CI; the saved-scan check (correlation under 0.2) run by hand on the two tapes and on two new ones, with the numbers in the pull request, because the plan rests on two scans; docs/rig/scan-details.md says the line above; CHANGELOG.md: "Scans are sharper when the phone's picture slides between photos."

**Split when taken:** 1. `steady.rs` with evidence A (stripe edges) and the bench. 2. Evidence B (the room's own texture). 3. The loop with the reading, tied to the white photo, and the size saved in scan.toml.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-hold-the-picture-still.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
