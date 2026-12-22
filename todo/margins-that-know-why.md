---
id: margins-that-know-why
title: Each side keeps just enough distance, and lumap says why
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/outline_surface.rs, crates/lumap-vision/src/align/measure.rs, crates/lumap-app/src/editor/scan/align/run.rs]
depends: [the-proof-pass, one-solve-for-the-whole-room]
added: 2026-12-15
---
Where the two differ on a side that nobody saw, the wider margin of the second plan wins (1.5 % of
the width, 6 px at least); on sides that were measured, the cap of the first.

The plan: Margins that know why.

What: Set how far the light stays inside each side from the kind of edge and its own error, not 4
px everywhere.
Why: The faults listed at the end. No bright sliver on the wall behind the box, and no dark rim
round a panel that needs none. How, in projector px, `s` being the side's error there:

| The side is | Pull in | Why |
| --- | --- | --- |
| A crease or a flat line, lit on both sides | 0 | Both light the same line |
| Flat, with plain wall beyond it on the same plane | 0 to 1 | A pixel over looks fine |
| On a depth step, the near face | `2 s + b`, from 1.5 to 8 | Spill lands far behind and shows |
| On a depth step, the far face's cut | `2 s`, outwards | Keeps its light off the near edge |
| The projector's frame | 2 | [doc] |
| Very steep light (over 8 projector px per camera px) | 20 | [doc] |

`b` is half the projector's blur there, from `sharp`. After the proof, `s` is the measured error,
so I expect most margins to shrink from 4 to about 2. Use `lumap_core::inset` (it keeps sides
straight). Pull in the *mask or quad*, never the frame, so the picture does not shrink. Keep the
exact line in the model and the margin apart, so it can be changed later with a slider per
surface.
Files: `crates/lumap-session/src/outline_surface.rs` (replaces `GUARD`); new
`crates/lumap-vision/src/room_model/margin.rs`; the surface inspector.
Needs: `one-solve-for-the-whole-room` (errors), `a-wall-minus-what-hangs-on-it` (who is in front),
the blur map. Stage eight's rim light tests the result.
Risk and fallback: errors too optimistic: light spills. Until a proof has run never go under 3 on
a depth step; with no error known, 4 as today.
Done when: on the bench under 2 % of depth-step length spills by more than 1 projector px, and the
dark rim is thinner than today's on average. On the wall: no bright line behind any box at full
white.
Size: small. Value: 3. Sure: 4.

The faults:

- **One margin for everything.** [code] `GUARD` is 4 projector px on every side that runs along a
  depth step, near face and far face alike, whatever the side's own error.

The plan: When the check cannot see a side.

What: A fixed order of things to try before a side is called unsure, then a safe shape for it.
Why: Today such a side is skipped. `Why` already names the reason; nothing acts on it.
How:

| Reason | Try | If still unseen |
| --- | --- | --- |
| Over-exposed | That colour again at a half, then a quarter level | Edge from `one-line-for-each-side`, light checked by the rim photo |
| Too dark, no light seen | Full level, 7 frames, rest of the picture dark | Pull in |
| No edge (same colour both sides) | The depth step from the scan's readings; the code's end on the face | Opposite side plus the face's plane and shape |
| Light moves but the reading does not | It is another edge: take the next rival | Unsure |
| Hidden from the camera, lit by the projector | The second camera when there is one | Pull in by 1.5 % of the width, 6 px at least |
| On the projector's frame | Clamp 2 px inside | Say "ends at the picture's edge" |
| Grazing light (over 8 projector px per camera px) | One vernier photo: tilt the light's edge across the side, so the spot where spill starts marks the edge | Pull in 20 px, say "too steep" |

Pull in by twice the side's error, soften the edge by as much, and mark it. Two extra colours of
photos at most in a scan.
Files: `align/measure.rs` (`Why`), new `align/ladder.rs`, `editor/scan/align/run.rs`.
Needs: `proof-light-with-a-code`, `one-line-for-each-side`, `the-proof-pass`. Risk and fallback:
the extra photos are capped; unsure is always allowed.
Done when: on the bench at least half of the sides today's check gives up on are measured within
1.5 px, and none of the rest spills over 2 projector px. On the wall: no side vanishes silently.
Size: medium. Value: 4. Sure: 3.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. `GUARD` is still `4.0` in `crates/lumap-session/src/outline_surface.rs`.
`lumap_core::inset` is `crates/lumap-core/src/inset.rs`. `Why` is in
`crates/lumap-vision/src/align/measure.rs`. `crates/lumap-vision/src/room_model/` exists
(`mod.rs`, `build.rs`, `model.rs`, `validate.rs`), so `margin.rs` has a home; `align/ladder.rs`
does not exist. The lab's `outline_surface` action takes a `guard` already
(`crates/lumap-control/src/lab/route_wire_tests.rs`), which is the expert's way to set a
margin by hand and must keep working.

UI/UX. A person presses nothing new in this change.
- What they notice: no bright sliver on the wall behind a box, and no dark rim round a panel
  that needs none.
- Where a side was pulled in for a reason, the surface's inspector in Map says so beside
  that side, in plain words, with the number on hover for the expert: "Kept 6 px inside:
  nobody could see this side", "Ends at the picture's edge", "Too steep to measure here:
  kept 20 px inside". No side vanishes silently.
- A side the check gave up on is marked unsure by a word and a mark on the canvas, not by
  colour alone.
- The slider per surface that the plan mentions is for later; keep the exact line and the
  margin apart in the model so that it can be added, and do not add it here.
- Margins are set as part of a scan, so they are in the scan's undo step.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Words to update: `docs/rig/scan.md` and `docs/rig/alignment.md` (what the words beside a
  side mean), `docs/plans/one-scan.md`, `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. Add a UI test that opens a surface whose side was pulled in and
reads its sentence.

Split when taken. Two plans share this file:
1. "Margins that know why": the margin per kind of edge, replacing `GUARD`.
2. "When the check cannot see a side": the ladder of things to try, in `align/ladder.rs`,
   which needs `proof-light-with-a-code`, `one-line-for-each-side` and `the-proof-pass`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-margins-that-know-why.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs one-solve-for-the-whole-room; added to depends.
