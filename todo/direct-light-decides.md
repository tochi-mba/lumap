---
id: direct-light-decides
title: A place counts as reached when the stripes switch it, not when it is bright
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/unreached.rs, crates/lumap-vision/src/trouble.rs, crates/lumap-vision/src/doubt.rs]
depends: []
added: 2026-12-15
---

The plan: Direct light decides, not brightness.

What: A pixel counts as reached by the projector when the stripes switch it, and each bit is
judged against its own direct light.
Why: The faults listed at the end: 36 to 52 % of "lit" pixels are not switched on both axes, and
up to 20 % of good ones are dropped [real]. Xu and Aliaga got 1.8 to 2.5 times the points with
such a rule [read]. The user sees readings on dark wood, and no false surface in a shadow that
merely glows.
How:
1. After stage one's gains: direct `d` = the second largest `|P - Q|` over pairs with 8 to 64 px
   stripes; rest `i = (white - black) - d`.
2. Reached: `d` over 4 times the noise on both axes, and in at least 3 of the 5 widest pairs the
   swing is alike within a factor 2. This replaces `min_contrast` 20.
3. Bits: if `d > i`, the brighter photo wins. Otherwise "on" only over `max(d, i)`, "off" only
   under `min(d, i)`, else undecided and left to the fit in `read-the-greys`, which can still
   place the pixel from the other pairs.
4. **A switched sign is a message.** Where a wide pair says the opposite of what neighbours and
   finer pairs say, bounced light beat direct light there. Flag the tile for 7; do not guess.

Files: `graycode.rs` (`DecodeSettings`, `finish`), `unreached.rs`, `trouble.rs` (a reason "glow"),
`doubt.rs`.
Needs: stage one's gains first. Stage six's "light layers" wants the same two pictures: compute
them once, here, and save them.
Risk and fallback: blur looks like bounced light. So compare with the tile's own blur, and where
under 3 pairs are readable keep today's rule.
Done when: on the bench, with a white wall lighting a side wall, wrong readings fall to a quarter
of today's and correct ones do not fall. On the wall: the area behind a chair shows as "not
reached".
Size: small. Value: 4. Sure: 4.

The faults:

- **Lit is not the same as readable [real].** Of the pixels that pass the white-minus-black limit
  (20 levels), 52 % in `room.scan` and 36 % in `dream.scan` are not clearly switched by the wide
  stripes on both axes: probably bounced light. The same limit also drops good pixels: 20 % of the
  clearly switched ones in `dream.scan`, 1 % in `room.scan`. (Part of that is stage one's moving
  exposure.)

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
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
