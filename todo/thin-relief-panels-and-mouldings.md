---
id: thin-relief-panels-and-mouldings
title: Door panels and mouldings stand a centimetre off their door, and lumap knows
status: open
priority: 3
area: scan
files: [.claude/skills/lumap-show/references/fitting.md]
depends: [one-solve-for-the-whole-room, depth-from-one-scan]
added: 2026-12-15
---

Depth is 3 to 5 times weaker than this plan reckons when the phone stands close beside the
projector, as on the owner's rig. Ask for the second look first.

The plan: Thin relief: door panels and mouldings.

What: Parts of a face standing 5 mm to 3 cm proud or sunk get the face's plane plus one offset.
Why: Panels are the nicest thing to light on a door and today they vanish in the 11.5 px
tolerance. Light shift per cm of depth = `f b / Z^2`: at Z 2.5 m and 0.5 m between camera and
projector, 1 cm is 1.8 projector px or 0.8 camera px; at 0.3 m 0.5 camera px; at 1 m 1.6 (focal
lengths 2300 and 1000 px). So a sunk panel of 1 cm is measurable with a few hundred readings
(middle plane error 0.3 to 0.6 px) but a 2 cm wide moulding, 8 camera px across, is not a face: it
is a pair of lines.
How:
1. In each plane region take what is left, `k - m.X`, in projector px; average in 7 px cells
   weighted.
2. Cut it into rectangles bounded by photo edges from the edge stage (closed outlines inside a
   face). For each: is the mean offset beyond 4 errors? One number, so 30 fine readings are
   enough.
3. With 3D the offset plane is exactly parallel (`m - m_inf` times a factor). Without it, offset
   the relief evenly: over one panel the difference is tiny [guess; check on the bench].
4. Use the offset for light only when it moves the light by over 0.3 camera px. Otherwise keep the
   parent's plane and only take the outline: one warp for the whole door is calmer.
5. Panels of one door get one shared offset if test (b) of `one-solve-for-the-whole-room` allows.
6. Mouldings: hand pairs of parallel lines 1 to 6 cm apart to the naming stage as "frame", so a
   side snaps to the same line all round (the "two mouldings" trap in `fitting.md`).
Files: new `crates/lumap-vision/src/planes/relief_parts.rs`.
Needs: `depth-for-every-reading`, `planes-that-count-themselves`, closed outlines. Gives: parent
and child faces, depth in mm for shadow looks.
Risk and fallback: gloss and lens leftovers look like relief. Demand a matching photo edge on at
least three sides; otherwise ignore.
Done when: on the bench 10 mm sunk panels are found in 90 % of doors at 0.5 m spacing with depth
within 3 mm, none on flat doors with printed frames. On the wall: light fits inside each panel,
all round.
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
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-thin-relief-panels-and-mouldings.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
