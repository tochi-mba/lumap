---
id: know-what-kind-of-room-it-is
title: lumap says how much a scan can know before it trusts a size
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/calib/trust.rs, crates/lumap-session/src/scan/room3d.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-15
---
The deciding is written (2026-12-22, not built or run: `docs/plans/untested/know-what-kind-of-room-it-is.md`):
`crates/lumap-vision/src/calib/trust.rs`, `judge(&Scan) -> Trust`, with one enum `Knows` for every
stage to read, its sentences (`Knows::says`) and the tested numbers (`Tested`). Nothing calls it
yet, so a person sees no change. What is left is to ask it about a real scan and to show the
answer.

**In plain words:** from one scan lumap sometimes cannot know depth or true sizes (a bare flat
wall gives none), but the maths still gives confident numbers. Before any size is trusted, lumap
works out which of these cases this scan is and says it.

How `judge` decides, in this order:

| Answer | When |
| --- | --- |
| `Nothing` | Under 60 clean readings |
| `OneFlatWall` | One plane takes 95 % or more of the fine cells |
| `Disagrees` | A face is over 3 degrees off its own photo edges, or something is behind the camera |
| `Full` | A second plane over 10 % of the cells; the equations' smallest eigenvalue and every face's depth over 5 times their error; the equation left over agrees within 3 errors; no face turns over 3 degrees when the focal length is two errors off; **and each face is within 3 degrees of its own level edges when only the faces of another direction (level edges over 3 degrees from its own) say where infinity is** |
| `FacesUnchecked` | The equations fit, but for some face those of another direction cannot say where infinity is, so nothing checks its level edges: every room with fewer than three level directions, like two walls (also when each is seen as two faces) or a third face along one of the two |
| `DepthUnsureTilt` | The equations are too weak or nothing checks them, but where infinity was last time is given and passes the two tests |
| `FacesOnly` | No depth, but up and level edges on a face |

The depth and the focal length tests are not in the first plan: a good fit hides both a relief too
noisy to give depth and a wrong focal length, which turns every slanted face.

**Left:**
1. `crates/lumap-session/src/scan/room3d.rs`: build a `Scan` from a `ScanData` on the job's thread
   and keep the `Trust` beside the room. With no faces `judge` can already say `OneFlatWall` and
   `Nothing`; `FacesOnly` and more need each face's outline (`planes-that-count-themselves`), its
   edges (`calib::directions`) and an honest focal error (`the-phones-focal-length`; a guessed
   focal length is about 0.15).
2. The sentences on screen, as below.
3. `lenses-remembered` gives `Scan::last_time`; until then `DepthUnsureTilt` is never the answer.
4. Two walls are the commonest room, and they now answer `FacesUnchecked`. The crease between them
   cannot check them (it is where their reliefs are equal, wherever infinity is). Two walls known to
   be square might, or where infinity was last time (which already gives `DepthUnsureTilt`). Prove
   any such check on drawn rooms with wrong level edges before it earns `Full`.
5. `FacesOnly` still says lumap knows the shape of each surface. That shape comes from the face's own
   photo edges and nothing checks them either: decide its words before a person reads them.
6. Written, not built (2026-12-22): the halves of one wall no longer check each other, so the same wrong
   level edges on both are never `Full`. The price: two sound walls in halves need a third face that
   turns another way, as two whole walls do. Still not seen: level edges wrong in two of three
   directions at once, in a way that agrees (about 2 such rooms in 80 in a Python copy). Have someone
   who did not write it read it: "Third pass: halves of one wall" in the untested file.
7. On the wall: aim at one bare wall; lumap says "One flat wall: no depth here." and still makes a
   good surface.

`NotKnown` and its `says` (two scans) are in crates/lumap-vision/src/stereo_pose.rs. The trouble
reasons in `doubt.rs` are about places to read again, not about the room: nothing is needed there.

**UI/UX:**
- Where: the scan's result (crates/lumap-app/src/editor/panels/scan/done.rs) and wherever `Room3d::says` is shown today (the room view).
- One line per rung, in a person's words, each with what to do to get more:
  1. "lumap knows this room's depth and shapes."
  2. "lumap knows the depth here, but is not sure how the walls lean."
  3. "lumap knows the shape of each surface, but not how far things stand out. Scan from a second place to get depth."
  4. "lumap found the surfaces, but nothing in view checks how far they stand out or which way they face. Scan again with one more surface in view that faces another way, like a board stood at an angle."
  5. "One flat wall: no depth here." (nothing to do; surfaces are still good)
  6. "The scan saw too little to measure the room. lumap placed things the simple way. Scan again with the room darker."
- Never the words rung, eigenvalue, plane or misfit. An expert gets the tested numbers in the scan's details (folded).
- The refusals (a face over 3 degrees off its own edges, something behind the camera) say "This scan does not agree with itself, so lumap does not trust its sizes" with **Scan again**.
- The line is text with an icon that differs by shape per rung, read out by a screen reader. Nothing changes in a live show.

**Done looks like:** the tests of `trust.rs` pass in CI; a UI test opens a made flat-wall scan's result and reads "One flat wall: no depth here."; docs/rig/scan-details.md has the six lines and what each means; an ADR for the enum every stage reads; CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-know-what-kind-of-room-it-is.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, w4/know-what-kind-of-room-it-is): Written 2026-12-22, not built or run: see docs/plans/untested/know-what-kind-of-room-it-is.md
