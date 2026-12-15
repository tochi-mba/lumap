---
id: scan-check-first-aid
title: The wall check stops saying 'aligned' when it could not see
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/closer/mod.rs]
depends: []
added: 2026-12-15
---
Small and needs nothing. Coordinate with camera workers on closer/mod.rs and settings.rs.

The plan: Small repairs to make now.

What: Six faults that need no new method.
Why: Each can hide or cause a wrong map today.
How:
1. `Report::aligned`: not aligned while a side was not measured for a reason other than `OnFrame`.
2. Auto mode: compare with the last round and undo a surface that got worse (`history` is there).
3. `edge_reach` from 8 to 4 camera px, 8 only on a second try when nothing was found.
4. `follow.rs`: move all control points of a mesh; slide a surface as a whole, do not clamp
   corners.
5. `studio.rs`: put the photo's number into the noise seed; give the box its own plane.
6. Close-ups: agree on one default. For a one-press scan it should be on.
Files: those named, with `closer/mod.rs` and `settings.rs`.
Needs: nothing. Risk and fallback: `rim-light` may make existing tests fail honestly; fix the
thresholds, not the noise.
Done when: one test each; a mesh surface followed over 8 px is still a mesh.
Size: small. Value: 4. Sure: 5.

---

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
