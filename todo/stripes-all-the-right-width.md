---
id: stripes-all-the-right-width
title: Stripes of even width for hollows and soft cameras
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/graycode.rs]
depends: [one-second-pass, hold-the-picture-still, scan-bench]
added: 2026-12-15
---

The plan: Stripes that are all the right width.

What: A Gray code in which every pattern has stripes 16 to 64 projector px wide: none too wide,
none too fine.
Why: Every pair then helps place every pixel. Best of all codes tried: 0.27 projector px against
0.51 on a soft phone with a little slide left, 0.35 against 0.73 with only 25 levels of light
[sim]. The very wide stripes, which bounced light spoils [read], are gone. Each pattern lights
about half the picture, so the exposure should hold still too.
How: The 10-bit code of Goddyn and Gvozdjak on units of 2 projector px: 1024 words, 960 used
across and 540 down; stripes 8 to 32 units, 10 on average; 10 pairs an axis, so 40 photos against
44. Keep it as a table made once. Read with the score of `read-the-greys` over the whole width,
then the parabola. Wrong places show as a low best score or a close second. Start it inside
`one-second-pass`, for glow and unread cells, where plain Gray has failed anyway. Make it the
first pass only if the bench *and* three saved sets of photos show it better.
Files: new `crates/lumap-vision/src/even_code.rs`; `graycode.rs` (choice of code), `session.rs`.
Needs: `read-the-greys` (done) and `hold-the-picture-still`. Gives cleaner readings in hollows and on
soft cameras.
Risk and fallback: it has **no rough reading to fall back on**: where a place cannot see 16 px
stripes, plain Gray still gives 64 px and this gives nothing. A cell whose best score is under 0.8
keeps the Gray reading.
Done when: on the bench with bounced light, wrong readings fall to a quarter of plain Gray's, and
a soft camera reads within 0.4 projector px. On the wall: the inside corner of a white shelf reads
without holes.
Size: medium. Value: 4. Sure: 3.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Where it lives (checked 2026-12-22): crates/lumap-vision/src/graycode.rs (`GrayCode`, whose
`frames()` count also drives the time a scan says it will take, in
crates/lumap-session/src/scan/how_long.rs), crates/lumap-vision/src/graycode_softread.rs for the
score, crates/lumap-session/src/scan/session.rs. `read-the-greys` is no longer on the list, so
its score exists. `cargo xtask scan-bench` is the bench.

UI/UX: No new UI: nothing to press and no new words. What a person notices is fewer holes in
hollows (the inside corner of a shelf) and on a soft phone. Two things they could notice by
accident, to get right: (1) the number of photos changes (40 against 44), so
`how_long::one_projector` must count the code really used, or the scan will say a time that is
not true; (2) the stripes on the wall look different from before, which is fine, but they must
never change faster than 3 whole pictures a second. It runs inside the
scan, which owns the wall, so nothing of it can appear during a live show. Guide: one sentence in
docs/rig/scan-details.md; CHANGELOG line only when it becomes the first pass.

Done looks like, as a test: a unit test that every one of the 1024 words differs from its
neighbour in one bit and no run is shorter than 8 or longer than 32 units; the bench numbers in
"Done when" above, written into the change with the rooms used; a scan with the new code off
gives the same map as today.

Size: one change (the table, the choice, the bench), as long as it stays inside the second pass.
Making it the first pass is a second change, after the three saved sets of photos agree.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
