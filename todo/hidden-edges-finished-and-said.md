---
id: hidden-edges-finished-and-said
title: Edges the camera cannot see are finished by rule and marked
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/outline_surface.rs]
depends: [one-solve-for-the-whole-room, corners-from-crossings, every-edge-says-what-it-is, one-line-for-each-side, sides-carried-by-their-owner]
added: 2026-12-15
---
The plan: Finish hidden edges, and say so.

What: When something stands in front of a side, continue the side behind it if the evidence
allows, keep light off the thing in front, and mark which part was never seen.
Why: Nothing in the finder continues a side behind a thing in front [code], so a vase before a
frame bends the frame's outline or splits it. The user gets a whole frame, with the vase left
dark.
How:
1. A side is hidden, not ended, where it stops at a **step** whose nearer side is another object.
2. Join two pieces when they lie on one line within 3 errors and have the same kind and step
   direction. For curves: one ellipse or smooth curve fits both, with a bend of at most 90
   degrees. Trust it by the visible share: over 50 % sure, 20 to 50 % marked, less not joined.
3. A side with one visible piece may run on to where the next side's line crosses it, if that side
   is seen too. That corner is marked "worked out".
4. A wholly hidden side (behind a sofa, beyond the light) is not invented. The surface ends at the
   thing in front or at the light's border, along that line.
5. The thing in front becomes a cut-out, with its outline from `sides-carried-by-their-owner` or
   `outline-from-the-shadow`.
Files: new `crates/lumap-vision/src/side/hidden.rs`; `crates/lumap-vision/src/find/mod.rs`;
`crates/lumap-session/src/outline_surface.rs` (cut-outs exist: `cut_out`).
Needs: `one-line-for-each-side`, `sides-carried-by-their-owner`, `every-edge-says-what-it-is`,
`corners-from-crossings`. Gives the finder whole rectangles, and the proof stage a list of parts
it cannot check.
Risk and fallback: two separate frames in a row look like one frame with something before them.
Join only if a *step* lies between, never across a paint edge or a gap of wall.
Done when: synthetic frames with a quarter of one side hidden come out whole, with corners within
1 px, and two separate frames are never joined. On the wall: a frame behind an object stays a
rectangle and the object stays dark.
Size: medium. Value: 3. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** `cut_out` is in crates/lumap-session/src/outline_surface.rs (line 267); the finder is crates/lumap-vision/src/find/mod.rs; `side/hidden.rs` does not exist. All the to-dos under Needs are still open, and `depends` names only one-solve-for-the-whole-room: check the order in docs/plans/one-scan.md before taking it.

**UI/UX:**
- Where a person sees it: after a scan, when surfaces are offered (crates/lumap-app/src/editor/panels/scan/mapped.rs and done.rs), and on the canvas.
- A side that was worked out, not seen, is drawn dashed, and a corner that was worked out has a hollow dot: a shape, not a colour alone. Hovering says "Worked out: the camera could not see this part" and, for the corner, "This corner is where two sides would meet".
- The surface's line in the list says "1 side worked out" so it is found without hovering, and a screen reader hears it.
- The thing in front is kept dark by a cut-out that is listed under the surface as "Kept dark: something stands in front here", with **Light it anyway**, which removes the cut-out. One undo brings it back.
- A person who disagrees drags the dashed side as any side; after a drag it is theirs and solid.
- A side wholly hidden is not invented: the surface ends at the thing in front, and the hint says "The rest is hidden. Move the thing, or scan from another place."
- Live show: nothing changes; this is scan time only.

**Done looks like, besides the tests above:** a UI test through the scan's result with a made scan (a frame with a vase before it) finds the surface with "1 side worked out", the cut-out's line and **Light it anyway**, and one undo after pressing it; docs/rig/scan.md shows the dashed side with a picture; CHANGELOG.md has a line.

**Split when taken:** 1. `side/hidden.rs`: joining pieces and the trust shares (pure, the synthetic tests). 2. The cut-out for the thing in front. 3. The dashed side, the words and the guide.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-hidden-edges-finished-and-said.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs corners-from-crossings, every-edge-says-what-it-is, one-line-for-each-side, sides-carried-by-their-owner; added to depends.
