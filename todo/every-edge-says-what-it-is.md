---
id: every-edge-says-what-it-is
title: lumap knows a real edge from a fold, a print and a shadow
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/depth.rs, crates/lumap-vision/src/room_features/mod.rs, crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/scan/data.rs]
depends: [one-line-for-each-side, creases-and-steps-meet-exactly]
added: 2026-12-15
---

The second part is the strongest evidence of all when there is a second look: paint stays where it
is, a step slides.

The plan: Say what each edge is.

What: Give every fitted side a kind from measured evidence: step, fold, paint or print, room
shadow, projector shadow, reflection, or the border of the projected picture. "Unsure" is a kind
too.
Why: Removes the faults listed at the end. The user stops getting surfaces made from a lamp's
shadow, a picture on a book cover or a shine on a door. RINDNet, which must guess from one photo,
scores 0.28 on light edges. The scan has a switchable lamp and a map.
How: Compare two strips 2 to 6 px to each side of the line, over its whole length.

| Evidence | How it is measured | Speaks for |
|---|---|---|
| The map jumps across the line | Each side's own fit, taken to the line. The difference **along the one direction jumps can have** (`creases-and-steps-meet-exactly`), divided by its error | Step |
| The map is continuous, but its slope changes | Difference of the two slopes, divided by its error | Fold |
| Brightness ratio across the line, projector's light only (W-B, r1) and room light only (B, r2), both in true light | r1 and r2 alike, and far from 1 | Paint |
| The same two ratios | r2 far from 1 while r1 is near 1 | Room shadow |
| The projector's light is close to zero on one side | W-B against its neighbourhood, and `outline-from-the-shadow` confirms where it starts | Projector shadow |
| White has the edge, direct light has none | Stripe minus inverse, stripes of 16 to 32 projector px | Reflection or bounced light |
| Readings far from their neighbours on a shiny place | `trouble` reasons, `Correspondence::agrees` | Reflection |
| Projector coordinate within 3 px of the picture's border | the map | Border of the picture |
| Colour differs at equal brightness | R/G and B/G ratios | Paint |

Each row gives a log-likelihood. Add them. Set the weights by logistic regression on the synthetic
rooms and ship the numbers as constants. If the best kind leads by less than 3 (about 20 to 1),
say unsure. Judge the side in thirds, since it can change kind halfway.
What each kind is for: steps and folds bound surfaces. A closed shape of paint edges is also a
surface when it is the outermost one (a flush door, a poster, a panel). Paint inside it is detail,
not a surface. Shadows, reflections and the picture's border never make a surface.
Files: new `crates/lumap-vision/src/side/kind.rs`; `crates/lumap-vision/src/depth.rs`;
`crates/lumap-vision/src/room_features/mod.rs` (use its inputs at last);
`crates/lumap-vision/src/find/mod.rs`; `crates/lumap-session/src/scan/data.rs` (keep the black
photo in colour).
Needs: `one-clean-photo-in-true-light` for true ratios; readings from the correspondence stage.
Gives the finder a reason to keep or drop a shape, and the namer a hint.
Risk and fallback: a side that runs along the one jump direction shows no jump even at a real
step, so the jump row is left out there, not counted against. In a dark room the black photo holds
nothing, but then there are no shadows of room lamps either. Unsure sides behave as today.
Done when: on synthetic rooms with prints, a lamp's shadow and a shiny panel, 95 % of sides given
a kind have the right one, and under 10 % are unsure. On the wall: no surface from a shadow or
from a print inside a poster.
Size: medium. Value: 5. Sure: 4.

The faults:

- **Kinds of edges are not told apart [code].** `room_features::extract` receives the white photo,
  the black photo and the map, and ignores all three.

The plan: Object, fold or paint.

**What:** for every edge in the photo, lumap knows whether something stands off there, the wall
folds, or it is only a change of colour.
**Why you would notice:** fewer false surfaces from posters and skirting; box edges are not missed
for being the same colour as the wall.
**How:** take the points in space 1 to 3 cm either side of the edge and fit a short piece of plane
to each side. *Step:* they are apart by more than three times the solver's doubt. *Fold:* they
meet at more than 5 degrees. *Paint:* neither. Comparing two looks gives a fourth answer. Put each
photo into projector pixels and look for the edge there: paint and objects stay put, a reflection
moves with the camera. An edge only one look has, where both read the wall, is *shine* and starts
no surface. Pass the answer on as a weight: step 3, fold 2, paint 1, shine 0. Use it instead of
`depth.rs:steps` (a jump of 9 projector px) only where the pose is known.
**Files:** new `lumap-vision/src/edge_kind.rs`; `lumap-vision/src/find/mod.rs`,
`lumap-session/src/scan/data.rs`.
**Needs:** a pose; *shine* needs a second full look (`a-second-full-look`).
**Risk and fallback:** things a few pixels wide have no plane beside them: answer "not sure" and
do as today.
**Done when:** on 50 synthetic rooms with boxes 3 cm deep and more, posters and folds, 95 % of the
edges are named right and no poster is called an object. On the wall: a poster and a box give one
object.
**Size:** medium. **Value** 4. **Sure** 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15. Paths are under crates/ unless they start with docs/ or todo/. Read
from the code of 0.14.0 and 11 saved scans of one room on 2026-12-15. Proved: the code can only do
that. Measured: a script over saved scans. Worked out: a made-up room, best case. Stages 1 to 8,
their order and who owns what are in docs/plans/one-scan.md.

Added 2026-12-22 (to-do review).

Checked: `room_features::extract` is in `crates/lumap-vision/src/room_features/mod.rs`,
`depth::steps` in `crates/lumap-vision/src/depth.rs`; `crates/lumap-vision/src/side/` and
`edge_kind.rs` do not exist yet. The two plans above want the same thing by two routes
(brightness ratios with one look; planes either side with a pose). Build one module with one
answer per side, not two.

UI/UX: mostly none: fewer false surfaces is what the person notices. Two places show it:
- Where the scan lists what it found (`crates/lumap-app/src/editor/panels/scan/`), a shape that was dropped can be
  shown on request with its reason in plain words: "Left out: this is a shadow", "Left out:
  this is a picture on something flat", "Left out: this is a shine". Each has a button
  "Use it anyway", so a wrong call costs one click, and the choice is one undo step.
- An unsure side behaves as today and says nothing.
No words like step, fold, albedo or likelihood reach the person. `docs/rig/scan-details.md`
gets the table for experts.

Done looks like, added: the kinds reach the finder through the real scan path in a session
test (a made-up scan with a poster gives no surface inside the poster), not only in a vision
unit test.

Split when taken:
1. `side/kind.rs` with the one-look evidence table and its synthetic rooms.
2. The plane-either-side evidence where a pose is known, feeding the same kinds.
3. The second-look row (shine), after `a-second-full-look`.
4. The "Left out" list with "Use it anyway" in the scan result.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-every-edge-says-what-it-is.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
