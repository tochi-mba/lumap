---
id: ten-surfaces-worth-having
title: lumap offers the ten surfaces a person would pick
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/scan/data.rs]
depends: [one-solve-for-the-whole-room, object-tree]
added: 2026-12-15
---

A plain part of a wall counts as a full surface and its worth decides; the hand-made shows do use
them.

The plan: Ten surfaces worth having.

What: Score every face by what it would add to a show, take the best until the rest add little,
and keep the others under "More found".
Why: The faults listed at the end. A messy room gives ten good surfaces and not two hundred.
(Sorting alone cannot do it, see the table in section 1: it needs the faces from
`one-solve-for-the-whole-room` and `surfaces-in-true-perspective`.)
How:
1. **Refuse first**: under 60 projector px on its shorter side; too shallow (`stretch` over
   `SHALLOW`, which is worked out today and then ignored by "Add as separate surfaces"); covers
   over 95 % of the light; over half its outline is the projector's frame. A plain wall is the
   exception to the last two. Things stage six marks "keep dark" become cut-outs, not surfaces.
2. **Does it hold still?** Fit again with each half of the points and with edges 20 % weaker and
   stronger. If a corner moves over 2 camera px, the face drops one grade of sure.
3. **Near doubles**: two faces on one plane whose shapes overlap by 0.8 or more: keep the better
   supported one. Its rival stays as "the other edge" for `a-correction-teaches-the-rest`.
4. **Worth** = `sqrt(area) x light x focus x seen x kind`, each from 0 to 1. `light`: how much
   brighter the face gets under white (`white.png` minus `black.png`, compared with the other
   faces of the same scan only: stage one found the absolute value off by up to a factor of two).
   `focus`: from `sharp`. `seen`: the share of its outline with real edges. `kind`: 1 for a door,
   panel, frame, box face, screen, lamp or plain wall; 0.5 for unknown; 0.2 for clutter.
5. **Pick one at a time.** Each pick's worth shrinks by the share already covered by a picked face
   that is not its parent. Stop at 10, or when the next adds less than a fifth of the first.
6. **Whole or parts.** Offer the whole door. Choose its panels instead when there are two or more
   twins, each over 1.5 % of the picture. The other choice is one tap away (Split or Join).
7. Put the numbers in one table in the code, so that they can be tuned on the bench and not by
   feel. They are my starting guesses.
Files: new `crates/lumap-vision/src/room_model/choose.rs`; `find/mod.rs` keeps its order when
there is no model; `crates/lumap-session/src/scan/data.rs`.
Needs: `one-solve-for-the-whole-room`, `one-model-of-the-room`, `surfaces-in-true-perspective`;
the object stage's kinds. Gives `the-room-appears-already-mapped` its list.
Risk and fallback: it hides the one thing the user wanted. So "More found (7)" is always on the
screen with outlines, and a tap on any place in the photo offers the best face there, chosen or
not.
Done when: the bench gets a list of "things a person would map" for each room: at least 9 of 10
are in the chosen set and at most one in ten chosen is none of them. On the four saved shows the
share of hand-made surfaces met at 0.7 or better goes from 0 of 25 to at least 15. On the wall: no
chosen surface makes the owner ask "what is that?".
Size: medium. Value: 5. Sure: 3.

The faults:

- **The candidates are wrong, not just their order.** [scan] I copied the finder's method into a
  script and ran it on four saved scans whose shows were later mapped by hand (25 surfaces,
  leaving out those that fill the picture). Overlap is shared area over joint area; 1 is perfect.
- **No comparison between suggestions.** [code] Nothing removes doubles, checks overlap, or knows
  that a panel is in a door.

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
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-ten-surfaces-worth-having.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
