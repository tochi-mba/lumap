---
id: stubborn-sides
title: The last sides nobody can see: by colour, then by slanted light
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/features/prepared.rs, crates/lumap-session/src/scan/session_tick.rs]
depends: [one-line-for-each-side, one-second-pass]
added: 2026-12-15
---

Two separate tries for what is still unsure after everything else. The slanted lines are a wish of
the one second pass.

The plan: Edges that only colour shows.

What: Choose for each side the mix of red, green and blue that separates its two sides best, using
the scan's photos under red, green and blue light where they exist.
Why: The edge finder looks at brightness only, so a red door in a green wall of equal brightness
has no edge. Phone video usually keeps colour at half the resolution [memory], so colour edges in
one white photo are soft. Under a coloured lamp the same difference becomes one of brightness, at
full resolution.
How: For each side take the mean and scatter of both strips in all channels (3 from the white
photo, 3 more from the coloured lamps). Weights `w = S^-1 (m1 - m2)` (Fisher's rule), limited so
that no channel counts for more than 80 %. Use the mix in place of brightness when its contrast
over noise is 1.5 times better. One mix for a whole side. The mix is made in true light.
Files: `crates/lumap-vision/src/features/prepared.rs`; `crates/lumap-vision/src/side/peaks.rs`;
nothing to capture beyond stage one's shot list.
Needs: `one-clean-photo-in-true-light`, `one-clean-photo-in-true-light`; stage one's three colour
photos. Also feeds the paint row of `every-edge-says-what-it-is`.
Risk and fallback: colours slightly out of line with each other at the picture's border (lens):
compare each channel's line with the brightness line, and drop it if it is off by over 0.5 px on
sides where both exist.
Done when: two synthetic paints of equal brightness give a side within 0.4 px, and other sides do
not change by more than 0.05. On the wall: a colour-only border is found.
Size: small. Value: 3. Sure: 3.

The plan: Slanted lines for stubborn sides.

What: For a side that is still unsure, project thin lines that cross it at a shallow slant and see
where each one breaks.
Why: A slant works like the fine scale on calipers. With a slant of 1 in 12, finding the break to
3 camera px places the side to 0.75 projector px, and eight crossings average to about 0.3 [calc,
not tested]. It needs no edge in the photo and no good map at the step.
How: Only for sides that are steps with an error over 1.5 projector px after
`sides-carried-by-their-owner` and `outline-from-the-shadow`. Draw lines that meet the side 40
projector px apart at a slant of 1 in 12, in two positions, each with its inverse: 4 photos for
all such sides together, about 10 to 20 s (estimate). Follow each line in (P - Q)/(P + Q). On the
object it is straight in the object's own map. Where it stops or jumps along the direction from
`creases-and-steps-meet-exactly` is the break. Each break gives a point of the side in projector
px, and a robust line goes through them.
Files: new `crates/lumap-vision/src/side/slant.rs`; `crates/lumap-vision/src/closeup/`;
`crates/lumap-session/src/scan/session_tick.rs`.
Needs: `creases-and-steps-meet-exactly`, and lines from `sides-carried-by-their-owner`. Gives the
proof stage sides that its own light cannot check.
Risk and fallback: the object takes no light and there is no wall behind: no line is seen, so the
side keeps its place and its mark. A pattern on the object looks like a break: it must appear in
both positions.
Done when: on synthetic boxes started 4 projector px off, 90 % of sides end within 0.7. On the
wall: the spill along a box's side goes away.
Size: medium. Value: 3. Sure: 3.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Where it lives (checked 2026-12-22): crates/lumap-vision/src/features/prepared.rs exists;
`crates/lumap-vision/src/side/` does not exist (the side code today is
crates/lumap-vision/src/sides.rs and crates/lumap-vision/src/side_snap/), so "side/peaks.rs" and
"side/slant.rs" above are new files or mean those. crates/lumap-vision/src/closeup/ and
crates/lumap-session/src/scan/session_tick.rs exist. `one-clean-photo-in-true-light` is named twice
under "Needs" (a slip: one name was meant to be another; ask or read docs/plans/one-scan.md). It,
`sides-carried-by-their-owner`, `outline-from-the-shadow` and `creases-and-steps-meet-exactly`
are all still open on the list, and are not in `depends` above.

UI/UX: No new controls. What a person notices: a red door in a green wall gets its edge, and the
light no longer spills along a box's side. The slanted lines add 4 photos (10 to 20 s) at the end
of a scan, only when a side is still unsure: add them to the time the scan says
(crates/lumap-session/src/scan/how_long.rs) and to the progress words, in plain language ("One
more look at 2 edges"), never "slant pass". The thin lines are drawn only inside the projector's
reach, at normal scan brightness, no flashing. A side that stays unsure keeps its "check" mark on
the finish sheet as today; nothing fails loudly. It is part of the scan, so it cannot run in a
live show. Guide: docs/rig/scan-details.md; CHANGELOG when either half lands.

Split when taken (two separate changes, either order):
1. Edges that only colour shows (small; no new photos).
2. Slanted lines for stubborn sides (medium; new photos, depends on the second pass).
Each has its own "Done when" above; each needs its bench number written into the change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-stubborn-sides.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
