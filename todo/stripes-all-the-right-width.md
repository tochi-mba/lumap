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
Needs: `read-the-greys` and `hold-the-picture-still`. Gives cleaner readings in hollows and on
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

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
