---
id: first-outline-by-ring
title: A rough region becomes a clean outline in one piece
status: open
priority: 2
area: scan
files: [.claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/features/polygon.rs, crates/lumap-vision/src/outline.rs, crates/lumap-session/src/scan/surface/mod.rs]
depends: [object-tree]
added: 2026-12-15
---

It hands its sample points to one-line-for-each-side and never a finished outline.

The plan: Ring solver: from a rough region to the exact outline in one piece.

What: Move a region's whole outline onto the measured edges at once by finding the single cheapest
closed line in a narrow ring round it.
Why: Today `snap_outline` takes the strongest edge at each point on its own, so neighbours jump
between two mouldings (the rig's most common fault in `fitting.md`). This is also what makes a
soft network mask exact. Gain: from 5 to 10 camera px to within about 1 px before the side fit,
where an edge exists **[guess]**; the side fit of stage five does the last part.
How:
1. Unroll a ring of `R` pixels each side of the outline (`R` = 10, or twice a mask cell) into a
   strip: columns every 2 px along, rows every 0.5 px across. Corners of the region get extra
   columns.
2. Cost of a cell: `-ln p(edge)` from stage five's strength in noise units; plus a penalty when
   the two sides' planes are the ones the region should *not* separate; minus a bonus on a depth
   step or an attached shadow; minus a small bonus where the network's mask says 50 %.
3. Cost of moving between columns: `a * |d_row|`, limited to 2 rows. Solve exactly by dynamic
   programming, twice round, so it closes. 800 columns by 40 rows is milliseconds.
4. Also solve with the best path blocked. If the second path costs nearly as much, there are two
   candidate edges: keep both, mark those columns "two edges here" and let stage eight's light
   decide.
5. Cut into straight runs and arcs (`features/polygon.rs`, ellipse fit) and hand over runs with
   their sample points, per-run certainty, and "no edge here" gaps. A gap is bridged by the
   plane's own outline or the parallel side, never by an invented edge.
Files: new `crates/lumap-vision/src/objects/ring.rs`; `outline.rs` (`snap_outline` can use it);
`crates/lumap-session/src/scan/surface/mod.rs` (`snap_surface_to_edges`).
Needs: `object-tree` or `segmenter-as-a-vote` for the rough region; stage five's edge strength.
Gives stage five and the assembly stage ordered sides.
Risk and fallback: the ring does not contain the true edge: the cheapest path then hugs the border
of the ring; detect that (over 20 % of columns in the outer two rows), double `R` once, else keep
the region's own line marked unsure.
Done when: a synthetic double moulding with lines 6 px apart never mixes the two on one side; a
region disturbed by 8 px comes back within 1 px on 95 % of columns that have an edge. On the wall:
the Pick Surface outline of a white box on a white wall follows the box.
Size: medium. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Added 2026-12-22 (to-do review).

Checked: `snap_outline` is in `crates/lumap-vision/src/outline.rs`; `snap_surface_to_edges`
is in `crates/lumap-session/src/scan/surface/snapping.rs` and offered through `crates/lumap-session/src/state/objects_layout.rs`;
`crates/lumap-vision/src/objects/` does not exist yet.

UI/UX: the person presses what they press today (the outline is snapped when a surface is
picked from the scan, and by the snap action on a surface). What they notice: the outline
follows the box and not the moulding beside it. Where the solver finds two edges it cannot
choose between, or no edge, the outline there is drawn dashed on the canvas with a hover
line in plain words ("lumap is not sure of this side. Drag it if it is wrong."), so
doubt is shown by a pattern and words, not by colour alone. Snapping stays one undo step.
Nothing runs during a show. `docs/rig/scan-details.md` gets a paragraph;
`.claude/skills/lumap-show/references/fitting.md` loses the double-moulding fault once the
wall shows it gone.

Done looks like, added: `snap_surface_to_edges` is driven through the session in a test (a
made-up photo with a double moulding), so the ring is reached from the real way in, not only
in a vision unit test. The white box on a white wall is a `tryout/` card.

Size: one change (the dashed doubt can follow as its own if stage five is not there yet).

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-first-outline-by-ring.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
