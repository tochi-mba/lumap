---
id: media-draw-it-and-it-walks
title: Project Media: Draw it and it walks, a drawing climbs off the paper and along the shelf
status: open
priority: 1
area: library
files: [crates/lumap-core/src/pet.rs, crates/lumap-app/src/editor/panels/steps/pet_ledge.rs, crates/lumap-sources/src/pet.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life, media-flick-it-at-the-wall]
added: 2026-12-15
---

Build it from a photo of a drawing on paper. Drawing in the dark with a torch is a second way in
to the same walker, for later.

Pitch: A child's drawing peels off the paper, drops onto the real shelf and walks along it.

The moment: A felt-tip dinosaur the child finished a minute ago reaches the end of the shelf,
looks down, and leaps to the door frame.

How it works: Photograph the sheet with the phone, or drop in a picture. lumap straightens the
page, removes the paper, keeps the drawn shape and fills it like a paper puppet. If its lower part
splits into pieces, those are legs and swing in turn; if not, it hops. It follows the shelves the
scan found, with the same leaps Mote makes. The second thing you notice: more drawings queue up
and wave as they pass each other. If the page is ruled into four or eight boxes, the boxes play as
a flipbook instead. No scan: it walks the bottom of the chosen surface. Music: it steps on the
beat. No people needed. Kept: the cut-out, with the show, until removed; the page's photo is
deleted at once.

Settings: Size 5 to 40 % of the wall's height (15); Pace 0.5 to 2 (1); Where: along the shelves,
round the door, on one surface (along the shelves); Paper left in the cut-out 0 to 100 % (50).

Built from: `crates/lumap-core/src/pet.rs` (`path_along_ledge`, `placement`, `gaps`), `roam_path`
in `crates/lumap-app/src/editor/panels/steps/pet_ledge.rs`, `crates/lumap-sources/src/pet.rs`, the
shared `cutout.rs`, idea 19's way in from the phone.

Hard part: Pale pencil, lined paper, yellow light. Show the cut-out before it goes live, with one
slider, and thicken every line to 4 px.

Done when: at least ten of twelve test photos of drawings cut out right with no slider; a render
shows feet within 2 px of the shelf line.

Size: medium. Wow: 5.

Also asked for as "Draw something alive" (room fx), to fold in:

(painting)

Pitch: Draw in the dark with a torch and nothing shows; switch the torch off and the wall draws it
back, stroke by stroke, and then it gets up and walks away.

The moment: A child draws a wonky potato. It opens two eyes.

How it works: Strokes are recorded, not shown. When the torch has been off for a second and a half
the wall redraws them at double speed. Then simple rules: a closed loop gets eyes and legs, drops
to the nearest ledge and walks it; a long wiggle becomes a snake; a small blob is an egg that
hatches later; anything else stays as a drawing. Up to 12 live at once and they make way for each
other. The camera's delay cannot be seen because nothing is shown until you finish. People take
turns and everyone's creatures stay. A pinching hand works in place of a torch. No music needed.
No scan: a drawing webcam can still feed it, and the creatures walk along the bottom.

Hard part: A shaky torch makes tangled loops. Smooth and simplify the path first, count a loop as
closed when its ends are within 15 % of its size, and let anything under 30 px puff into dust.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-draw-it-and-it-walks.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
