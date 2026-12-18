---
id: small-parts-by-rule
title: Handles, switches and panels are found by rule, with no network
status: open
priority: 2
area: scan
files: [.claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/square.rs]
depends: [object-tree]
added: 2026-12-15
---

The plan: Small parts by rule: panels, handles, switches, sockets.

What: Once a door or wall is known, look for its expected parts inside the straightened face.
Why: No free network knows handles, switches or panels, and they are below what the map resolves
(a switch rocker was 3x8 camera px). `fitting.md` says to place them by proportion in a proven
parent.
How:
1. Straighten the parent face through its plane at 1 px per 2 mm (or its own scale when no size is
   known) from the fair photo. Average several photos first.
2. Panels: branches of the tree inside a door that are quads parallel to it. Enforce the pattern:
   equal margins left and right, shared lines between panels. Two edges 5 to 25 mm apart are a
   moulding, outer and inner, both kept and named.
3. Switch and socket: small, nearly square quads standing proud of a wall, 70 to 90 mm for one,
   twice that for a double [memory]; switches near a door edge at 0.9 to 1.2 m, sockets low or
   above a worktop. New UK homes put both between 450 and 1200 mm **[found]**. Score by square
   shape, size and place.
4. Handle: a small raised thing on a door's free edge at about half its height, casting a shadow
   in the direction opposite the projector.
5. A thing that fits well is also a ruler: a plate or a door height that comes out at 1.3 times
   the usual size says the scan's scale is wrong. Report it; do not correct it silently.
Files: new `objects/parts.rs`; `crates/lumap-vision/src/square.rs` (straightened view).
Needs: `object-tree`, `first-outline-by-ring`, 7, the plane, and sizes if there are any. Gives the
size stage a cross-check.
Risk and fallback: without a size only the shape and place count, and the part is marked
"probably". Never light a switch or socket by itself.
Done when: bench doors with 2 to 6 panels and a handle: all panels within 2 camera px, handle
found in 90 %, no part invented on a plain door. On the wall: "upper left panel of the door" is a
surface.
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
