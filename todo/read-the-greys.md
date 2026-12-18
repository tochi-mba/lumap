---
id: read-the-greys
title: The exact place inside a stripe is read from how grey it is
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/focus.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/closeup/mod.rs]
depends: []
added: 2026-12-15
---

Pays in full only together with hold-the-picture-still. Build this first, behind today's reading,
then that one.

The plan: Read the greys.

What: Keep today's bit-by-bit reading as the rough place, then find the exact place from how
bright the pixel was in every pair.
Why: The faults listed at the end. From 0.72 to 0.07 projector px on clean photos, 0.80 to 0.26 in
daylight [sim], with no extra photo. The user sees sides that sit still from scan to scan, and
soft phones that work nearly as well as sharp ones.
How:
1. Per pixel and pair `b`: `o_b = P_b/g_b - Q_b/h_b` in `f32`, gains `g, h` from stage one.
2. Expected value `m_b(p)` between -1 and 1: the stripe's +1/-1 profile smoothed by a box one
   camera pixel wide (the local slope) and a Gaussian of the local blur. Blur comes from
   `focus.rs` (how fast contrast falls from wide to narrow stripes), per 32 px tile and per axis.
   Tables: quarter-pixel steps, 8 blur levels.
3. Score `c(p) = sum(w o m) / sqrt(sum(w m^2) * sum(w o^2))`, only where positive. The pixel's own
   brightness drops out. `w = 1/noise^2` (`honest-error-on-every-reading`). Zero weight for
   clipped pairs and for pairs that do not switch this pixel.
4. Search only within 0.75 of a band (12 projector px at least) around today's reading, then a
   parabola through the best three steps.
5. Accept when the best `c` is over 0.9, no second peak over 4 px away comes close, and the place
   agrees with the rough bits. Otherwise keep today's reading and mark it coarse.
6. Remove the extra 0.5 from `coord` in the same change (`scan-planes-fitted-properly` and
   `sides-carried-by-their-owner` list the other half-pixel slips: one change, one test).

A wrong brightness curve hardly matters: read as if there were none, the error was the same 0.07
[sim]. Cost: about 1 to 2 s on one core for a 720p photo [guess].
Files: new `crates/lumap-vision/src/softread.rs`; `graycode.rs` (`Decoder` keeps the pairs,
`finish`, `coord`); `correspondence.rs` (`sample` between pixels instead of nearest); `careful.rs`
and `closeup/mod.rs` use the same reader.
Needs: stage one's exposure gains; `hold-the-picture-still` for the full gain. Gives planes, edges
and the lens fit readings that no longer come in steps of 4, 8 or 16 px.
Risk and fallback: a wrong rough place stays wrong, because the search is local:
`direct-light-decides` and stage four's line check catch those. Bounced light bends the greys: the
fit's remainder is then large, so today's reading stays.
Done when: on a synthetic wall with new noise per photo, blur 2 projector px and exposure 1 % off,
68 % of readings lie within 0.15 projector px and the mean shift is under 0.05 (my simulation of
today: 0.72 and +0.34). On saved `room.scan` photos: readings miss their smooth patch by under 0.8
projector px (today 1.28). On the wall: a fine grid on a flat wall looks straight, with no waves.
Size: medium. Value: 5. Sure: 4.

The faults:

- **The grey value is thrown away [code].** A pixel 70 % inside a stripe reads the same as one
  fully inside. Precision then comes only from stripes the camera can hardly see.
- **Half a projector pixel to one side [code, real].** `coord(true)` returns the band's middle
  *plus* 0.5. The middle of band 0 to 8 is 4.0; it says 4.5. Readings on an edge are right, so the
  two kinds disagree. In the `ambient` map every reading carries that extra half. `closeup/` uses
  `coord(false)`, which is right. The simulation shows a shift of +0.24 to +0.37 projector px.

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
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
