---
id: know-what-kind-of-room-it-is
title: lumap says how much a scan can know before it trusts a size
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/doubt.rs]
depends: []
added: 2026-12-15
---

The plan: Know what kind of room it is, before trusting anything.

What: A short ladder that says how much this scan can know, tested in order, and shown in plain
words.
Why: A flat wall or a wrong model fits perfectly and lies (table C). The user never sees a
confident wrong size. Other stages get a yes or no instead of guessing.
How:

| Rung | Test | What is given |
| --- | --- | --- |
| 1. Full 3D | Second plane over 10 % of fine cells; smallest eigenvalue of `depth-from-one-scan`'s equations is over 5 times its error; fourth equation agrees | Depth, angles, shapes, projector |
| 2. Depth, unsure tilt | Second plane, but level edges on one face only | `m_inf` from up and one level, plus "projector is like last time" (`lenses-remembered`) |
| 3. Faces only | No usable two-view rule, but level and up edges on a face | Direction and true shape of that face (`straight-on-by-the-rooms-own-edges`), no depth |
| 4. One flat wall | One plane takes over 95 % of fine readings within their error | Wall from edges or last time's numbers; if none, as today |
| 5. Nothing | Under 60 clean pairs | Today's way, said so |

Two tests that must always run, whatever the misfit: each face's direction against its own photo
edges (over 3 degrees: refuse), and every `Z > 0`. The misfit alone is **not** a test: it was good
in the wrong cases.
Files: new `crates/lumap-vision/src/calib/trust.rs`; `scan/room3d.rs` (`Room3d`,
`NotKnown::says`); the trouble reasons in `doubt.rs`.
Needs: `depth-from-one-scan`, `straight-on-by-the-rooms-own-edges` (done). Gives: one enum every stage
reads.
Risk and fallback: too strict: falls to today's behaviour, nothing breaks.
Done when: over 200 random rooms, at most 2 % of those marked "full 3D" have a face over 3 degrees
off, and a flat wall is never marked so. On the wall: aim at one bare wall; lumap says "one flat
wall: no depth here" and still makes a good surface.
Size: small. Value: 5. Sure: 5.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** from one scan lumap sometimes cannot know depth or true sizes (a bare flat wall gives none), but the maths still gives confident numbers. Before any size is trusted, lumap should work out which of five cases this scan is and say it, so a person never sees a sure-looking wrong size and later steps get a yes or no.

**Where it lives:** `Room3d` and its words are in crates/lumap-session/src/scan/room3d.rs (today: "Drawn flat: depth needs the wall scanned from two places.", "Drawn flat: <why>."); `NotKnown` and its `says` are in crates/lumap-vision/src/stereo_pose.rs (line 69 on); the trouble reasons in crates/lumap-vision/src/doubt.rs. `calib/trust.rs` does not exist. `straight-on-by-the-rooms-own-edges` is no longer on the list, and `depth-from-one-scan` is still open but not in `depends`: check both before taking this.

**UI/UX:**
- Where: the scan's result (crates/lumap-app/src/editor/panels/scan/done.rs) and wherever `Room3d::says` is shown today (the room view).
- One line per rung, in a person's words, each with what to do to get more:
  1. "lumap knows this room's depth and shapes."
  2. "lumap knows the depth here, but is not sure how the walls lean."
  3. "lumap knows the shape of each surface, but not how far things stand out. Scan from a second place to get depth."
  4. "One flat wall: no depth here." (nothing to do; surfaces are still good)
  5. "The scan saw too little to measure the room. lumap placed things the simple way. Scan again with the room darker."
- Never the words rung, eigenvalue, plane or misfit. An expert gets the tested numbers in the scan's details (folded).
- The refusals (a face over 3 degrees off its own edges, something behind the camera) say "This scan does not agree with itself, so lumap does not trust its sizes" with **Scan again**.
- The line is text with an icon that differs by shape per rung, read out by a screen reader. Nothing changes in a live show.

**Done looks like, besides the 200 rooms:** the random-room test runs in CI and can fail (at most 2 % of "full 3D" with a face over 3 degrees off; a flat wall never marked so); a UI test opens a made flat-wall scan's result and reads "One flat wall: no depth here."; docs/rig/scan-details.md has the five lines and what each means; an ADR for the enum every stage reads; CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-know-what-kind-of-room-it-is.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
