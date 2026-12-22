---
id: object-tree
title: Faces that belong to one thing are one thing
status: open
priority: 1
area: scan
files: [.claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/unreached.rs, crates/lumap-vision/src/find/mod.rs, crates/lumap-vision/src/wand.rs, crates/lumap-session/src/scan/data.rs]
depends: [creases-and-steps-meet-exactly]
added: 2026-12-15
---

Lives in the model of the room, not on the suggestions, which are made anew at every load.

Weak points.

**Colour does not separate objects [real].** One saved scan has 8 shapes fitted by hand (a door, a
door panel, a doorway, two wall parts, a box front, a carton, a round lamp). I ran the colour step
of `facets::segment` on that scan's camera photo at half size (the Canny part was not repeated):

| | Best region's overlap with the hand outline | Pieces the object broke into |
| --- | --- | --- |
| Door panel | 0.54 | 391 |
| Lamp | 0.50 | 123 |
| Wall part | 0.31 | 405 |
| Door | 0.25 | 1474 |
| Second wall part | 0.19 | 749 |
| Box front | 0.18 | 662 |
| Doorway | 0.08 | 2379 |
| Carton | 0.07 | 411 |

On `photo.png`, which is what the finder really uses, the picture fell into about 52,000 regions
at half size. The reason is plain: door 185,190,185; wall part 178,185,172; other wall
157,164,162. Fixed colour steps also cut a smooth wall wherever its shading crosses a step.

**It looks at the wrong picture [code].** `find_surfaces` and `wand::pick` use the photo resampled
into projector pixels, whose edges are sawtoothed by 5 to 15 px (`fitting.md`).

**"Flat" does not mean flat [code].** `Facet::flatness` is the share of pixels that have a map
value, which is nearly 1 after gap filling. No plane is fitted before a region is called "Flat
face". `FacetSettings::edge_weight` is never read.

**Bounced light counts as projector light [real].** In another saved scan the shadow behind a
chair was lifted about 30 levels by light bouncing round the room, three times the limit of 10 in
`unreached.rs`, so that shadow is recorded as "reached". With the phone's exposure corrected it is
about 65. Of the pixels that gained clearly, a third to two thirds were lit almost only by bounced
light (ceiling, side walls, shadows); the share depends on how the exposure is corrected.

**Clutter is four squares, first come first served [code].** The tiles are tried from the top left
and the search stops after four. `extract` is handed the white and black photos and the map and
ignores all three. (That ledges must be level to the pixel is already the task
`ledges-that-lean`.)

**No families and duplicates [code].** A door, its panels and its handle have no link to each
other. The same thing found by colour and by edges is listed twice; nothing removes overlaps
before the list is cut to 12.

**Nothing knows what light does on a thing [code].** White boxes, lampshades, switched-off
televisions and windows are all just suggestions, with no advice until a surface exists and a
trouble overlaps it.

---

The plan: Object tree: pieces joined by measurements, not by colour.

What: Replace the colour regions by a tree of merges over small pieces of the camera photo, where
each join is judged by plane, edge, light layers and tint together. Objects are branches of it.
Why: This is the core of the stage. It gives one entry per thing, families (door, panel, handle),
and no duplicates. Target: on the scan in section 1, all 8 hand shapes overlapped by 0.85 or more
(today's best is 0.54). This is a target, not a result: I have not run the tree, only looked at
single clues.
How:
1. Pieces: watershed on the edge strength of the sharp camera photo (full size, straightened
   lens), about 1500 to 3000 pieces. Piece borders therefore lie on photo edges already.
2. For each pair of neighbours measure: edge strength along the shared border in units of noise;
   plane disagreement, from stage four's plane labels and their errors (one piece alone has too
   few readings for a plane of its own); `|ln(gain ratio)|` just beside the border; difference in
   direct share and stripe contrast; tint difference. Pieces with no readings simply have fewer
   clues.
3. `p(border is real) = 1 / (1 + exp(-(w . x + b)))`. Six weights, fitted once by plain logistic
   regression on the bench's random rooms and stored as constants. No network.
4. Join the pair with the lowest `p`, length-weighted averages for the new border, repeat. Record
   the `p` at which each branch was born and swallowed.
5. A branch is a candidate when it lives long (`p_swallowed - p_born` over 0.3), is one flat face
   or one ellipse (stage four) or at least compact, and has photo edges under most of its border.
   Keep nested ones up to three deep. Two branches overlapping over 80 %: keep the better one.
6. A second pass groups faces into things: faces that share a depth-continuous edge and stand off
   the wall together (a box's front and top) get one parent.
7. Each candidate keeps its clues, so the list can say why: "in front of the wall by 20 cm", "same
   plane, different paint", "edge unsure on the left".
Files: new `crates/lumap-vision/src/objects/{mod,pieces,tree,pick}.rs`; `find/mod.rs`
(`find_surfaces` asks the tree first; `parent`, `kind`, `why` and `unsure` live in stage seven's
`room.toml`, because a `Suggestion` is made anew at every load); `wand.rs` (a click picks the
smallest branch under it, a second click its parent); `scan/data.rs` `derive`.
Needs: planes (stage four), edges (stage five), layers (`light-layers`). Gives stage five a region
to fit sides to, and the assembly stage its list.
Risk and fallback: a join too early swallows a pale thing into the wall; the tree still holds the
earlier branch, so a click or a vote (`segmenter-as-a-vote`) can bring it back. Fewer than 3
planes, or old scans without layers: today's finder, marked "by colour only".
Done when: on 200 random rooms, 90 % of visible faces over 40 camera px are found with overlap
0.85, and there is under one false surface a room; on the hand-fitted scan, run locally, 7 of the
8. On the wall: the found outlines are one per door, panel, box and shelf.
Size: large. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. `find_surfaces` is in `crates/lumap-vision/src/find/mod.rs`, `pick` in
`crates/lumap-vision/src/wand.rs`, the colour regions in `crates/lumap-vision/src/facets/`
(`flatness` and `edge_weight` are fields in `facets/mod.rs`),
`crates/lumap-vision/src/room_model/` holds the room's model (`room.toml`), and there is no
`crates/lumap-vision/src/objects/`. `ledges-that-lean` is no longer on the list.

UI/UX. What a person sees of this:
- Where: Map, with "Found surfaces" ticked, and the scan's done page. One outline per real
  thing (a door, a panel, a box, a shelf) in place of many ragged pieces and doubles.
- A click on a found thing picks the smallest part under the pointer; a second click picks
  what it belongs to (the panel, then the door). Say that once, on hover: "Click again for
  the whole door."
- Each found thing can say why it is one, in plain words, on hover or in its row: "Stands 20
  cm in front of the wall", "Same wall, different paint", "Not sure of the left edge". An
  unsure edge is said in words, not by colour alone.
- Old scans and rooms with fewer than three planes use today's finder, and the list says
  "Found by colour only" so the person knows why it is rougher.
- A thing swallowed by the wall (a pale box) can be brought back by clicking it.
- Nothing destructive: suggestions are made anew at every load; taking one is an undo step
  as today.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Keyboard: the found things are a list as well as outlines, reached with Tab, each named
  for a screen reader.
- Words to update: `docs/rig/scan.md`, `docs/design/picking-surfaces.md`,
  `docs/plans/one-scan.md`, `.claude/skills/lumap-show/references/fitting.md`, `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. The hand-fitted scan lives on the owner's computer: "7 of the 8"
is run there and reported as run or not run. Add a UI test that clicks a found panel twice
and gets the door.

Split when taken (the to-do says large).
1. Pieces and the measures between neighbours, pure, in `crates/lumap-vision/src/objects/`,
   with the six weights fitted on the bench.
2. The tree, the candidates and `find_surfaces` asking the tree first, with the fallback.
3. Families: faces grouped into things, kept in `room.toml`; the second click in `wand.rs`.
4. The reasons shown in the list.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-object-tree.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
