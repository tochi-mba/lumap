---
id: sizes-in-centimetres
title: Real sizes in centimetres, from things of known size or one typed length
status: open
priority: 2
area: scan
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/game/mod.rs, crates/lumap-sources/src/shape.rs, crates/lumap-app/src/editor/panels/inspectors.rs]
depends: [know-what-kind-of-room-it-is, depth-from-one-scan]
added: 2026-12-15
---
Where the two plans differ: two things of known size that agree may set an 'about' size with its
error shown; one typed length always wins; nothing prints a centimetre unless the scan says its
scale is known.

The plan: Centimetres by vote.

What: Every thing of known size that lumap recognises proposes a scale with an error. They vote;
the result is shown with its error, and one measured length always wins.
Why: The faults listed at the end. "Door, about 76 x 198 cm" instead of pixels; physics, ball
sizes and margins in mm. One scale serves the whole room once 3D is known. Gain: 3 % from a door,
1.5 to 3 % from a switch, about 1.5 % from two that agree [calc], against no size today.
How:
1. Candidates come from stage six's names: switch, socket, door leaf, sheet of paper, controller.
2. Measure the thing on its face's plane in units of `depth-from-one-scan` (or 6's, for that face
   alone). Thin things stand proud: use the plate's front, or height and width apart, and take the
   one seen straighter.
3. Each is a short list of sizes: switch {86, 80, 70x114}, door height {1981, 2032, 2040}, paper
   {A4, Letter}. Shape must match within 4 % first.
4. In log scale: a vote is a bump at `ln(true / measured)` per listed size, 1 to 3 % wide, plus a
   flat floor (10 %) for "it is something else". Add all votes up; the highest peak wins; its
   width is the error.
5. The country decides between lists: 86 and 1981 agree in Britain, 80 and 2040 elsewhere. Pairs
   of votes do this by themselves; a language setting may lean it, never set it.
6. Weak checks, width 25 %: wall 1 to 6 m away, floor to ceiling 2.2 to 3.2 m, door 60 to 95 cm
   wide. Two peaks left: take neither, offer one question ("How tall is this door?").
7. Optional and best: "hold a sheet of A4 flat on the wall for a second" or type one length. The
   controller's light bar makes it easy to find, but it must touch the wall.
8. Say "about" over 2 % error. Under 2 votes, or one under 70 % sure: shapes only, no size.
Files: new `crates/lumap-vision/src/calib/size.rs` with the list as a small table;
`crates/lumap-session/src/scan/calib.rs`; stage seven's `real` field.
Needs: `depth-from-one-scan` or `straight-on-by-the-rooms-own-edges` (done); `names-a-person-would-use`
and `small-parts-by-rule`. Gives: cm to all.
Risk and fallback: a cupboard door taken for a door: the floor and the checks catch one wrong
vote, not two that agree by chance; show which things were used ("from the light switch and the
door").
Done when: over 200 rooms with one thing in five misnamed, the size is within 4 % in 90 % of those
that get one, and the stated error holds in 90 %. On the wall: three lengths by tape within 4 %,
nothing typed.
Size: medium. Value: 4. Sure: 3.

The faults:

- **No centimetre anywhere [code].** No throw ratio, focal length or lens shift in the product
  either.

The plan: True shape, and sizes in centimetres.

What: Give each surface its real width-to-height, and its real size when the scale is known. Use
the shape wherever a picture is fitted.
Why: The faults listed at the end. Circles are round and faces are not squeezed. "About 82 by 204
cm" also shows at once whether the scan understood the room.
How:
1. Optional `real` on `Surface`: width, height, shape, the error of each, and where it came from.
2. **Shape**, the first that works: (a) the plane's place in 3D from the 3D stage; (b) the focal
   length `f` and the face's frame in the camera's picture: with `n2`, `n3` as in Zhang and He,
   `shape^2 = (n2' W n2) / (n3' W n3)`, `W = diag(1/f^2, 1/f^2, 1)`. Take `f` from all faces
   together, since one face alone is weak and one seen square on says nothing; (c) today's side
   lengths.
3. Error of the shape: carry the corners' errors through the formula. Over 5 %: shown as "about".
4. **Scale.** One camera and an uncalibrated projector cannot know it. One number settles the
   whole room: "How wide is this door?", asked once, optional, kept with the scan. Until then show
   shapes, not sizes. Usual sizes (a door's height, a light switch) may propose an answer, never
   set it.
5. `shown_aspect` and `rectified_aspect` use `real.shape` when present. A hand-dragged surface
   carries it on by its frame.
6. **Seen from the sofa.** On a wall seen very much from the side, true shape can look squashed
   from the seats; on the rig, shape as the camera sees it worked [doc]. Keep it as a choice per
   surface: *Real shape* (default) or *As seen from the camera*.
Files: `crates/lumap-core/src/project/mod.rs`, `crates/lumap-core/src/game/mod.rs`,
`crates/lumap-sources/src/shape.rs`; new `crates/lumap-vision/src/room_model/size.rs`;
`crates/lumap-app/src/editor/panels/inspectors.rs`.
Needs: `one-solve-for-the-whole-room`, `surfaces-in-true-perspective`; `f` and the scale from the
lens and 3D stages.
Risk and fallback: a wrong `f` gives wrong shapes everywhere. Check: faces with twins or known
shapes must agree. If (a) and (b) differ by more than 8 %, use neither and say so.
Done when: on the bench the shape is within 3 % for 90 % of faces, and, given one true width,
sizes are within 3 %. On the wall: measure three things with a tape, each within 3 %; a circle on
the most slanted surface measures round within 3 %.
Size: medium. Value: 4. Sure: 4.

The faults:

- **Pictures are stretched.** [code][scan] `shown_aspect` (`crates/lumap-sources/src/shape.rs`)
  and `rectified_aspect` (`crates/lumap-core/src/game/mod.rs`) take a surface's shape from side
  lengths in projector pixels. On one saved show, one surface is 2.44 wide for 1 high by that rule
  and about 1.87 to 2.05 in true perspective: a picture made for the first is squeezed to the
  second, 16 to 23 % too narrow. Another is off by about 14 %, three are within 2 %. (The camera's
  focal length was assumed, 900 to 1300 px, and on the worst one only half the readings lay on its
  plane: take it as a size, not a fact.)
- **No sizes.** [code] Nothing in core, session or vision holds a centimetre.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-sources/src/shape.rs`, `crates/lumap-core/src/game/mod.rs`, `crates/lumap-core/src/project/mod.rs`, `crates/lumap-app/src/editor/panels/inspectors.rs` are named by the task; `crates/lumap-vision/src/room_model/` exists (it holds `round.rs` and `model.rs`), so `room_model/size.rs` has a home. `crates/lumap-vision/src/calib/` exists (it holds `directions.rs`), so `calib/size.rs` has a home; `crates/lumap-session/src/scan/calib.rs` is not found: it would be new.

## UI/UX

- Where a size shows: on a surface's inspector (Design) under its name, and on the found thing's row after a scan. Words first, numbers for those who want them: "Door, about 76 x 198 cm" and, in the hover or details, "plus or minus 3 %, from the light switch and the door".
- "About" whenever the error is over 2 %. With no scale known, no centimetre is printed anywhere: shapes only ("a little taller than wide", or the ratio for an expert).
- Units: centimetres by default; inches where Windows' region uses them, with a choice in Settings. Never mix.
- The one question, asked once, optional, never in the way: on the scan's results, a quiet line "Tell lumap one real size and it will know them all." *Type a size*. Then: pick a thing by clicking it on the photo, a field "How wide is it?" with the unit beside it. Wrong input: "Type a number, for example 82". A typed size always wins and can be changed or removed; one undo step.
- When two guesses disagree: "lumap is not sure of the size: the door says one thing and the switch another." *How tall is this door?* Never a silent pick.
- Per surface: *Real shape* (default) or *As seen from the camera*, a choice with an accessible name and one undo step; old shows keep what they showed.
- "The A4 sheet" way: "Hold a sheet of A4 paper flat on the wall for a second." then "Got it." or "lumap did not see the sheet. Hold it flat, in the projector's light."
- Accessible names for the size field and its unit; all by keyboard. Sizes never appear on the projector. Nothing is measured during a live show.
- Guide: `docs/rig/scan.md` (sizes after a scan), `docs/design/surfaces.md` (real shape), `docs/reference/project-file.md` (the optional `real` field: no schema bump if optional). `docs/terms.json`: "about", "real shape". CHANGELOG under Added.

## Split when taken

The file holds two plans. (1) "True shape, and sizes in centimetres": the optional `real` on a surface, shape from the plane, `shown_aspect` and `rectified_aspect` using it, the per-surface choice, and one typed size setting the scale. (2) "Centimetres by vote": known things proposing a scale, the vote, the one question. Do (1) first: it gives (2) somewhere to put its answer and is useful alone.

## Test that drives the real way in

A UI test types one width on a fake scan's results and reads "76 x 198 cm" on another surface's inspector; a core test loads an old show with no `real` and saves it unchanged.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-sizes-in-centimetres.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs depth-from-one-scan; added to depends.
