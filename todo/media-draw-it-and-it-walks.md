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

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `path_along_ledge` and `PetPlacement` are in `crates/lumap-core/src/pet.rs`, `roam_path` in `crates/lumap-app/src/editor/panels/steps/pet_ledge.rs`; grep finds no function named `gaps` in `pet.rs`, so check what the to-do meant. The way in from a phone exists already: `POST /api/photo/upload` in `crates/lumap-control/src/web/photo_upload.rs` (JPEG, PNG and WebP by their first bytes, 16 MiB at most, the roles Full and Room, plain link or secure), and `drain_photos` in `crates/lumap-control/src/web/mod.rs` hands the photos over; grep finds no caller of `drain_photos` in `crates/lumap-app` yet.

On a real bedroom wall. A felt-tip dinosaur about 30 cm tall (15 % of the wall's height) walks along the top of the real shelf, feet on the shelf line, every drawn line thickened to 4 pixels so it reads at 3 m. At the end of the shelf it looks down and leaps to the door frame.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Draw it and it walks"; its picture: a child's drawing stepping off a sheet of paper onto a shelf.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then a photo of the drawing (from a folder, or "Take a photo with your phone"). lumap shows the cut-out on black before anything reaches the wall, with one slider, "Paper left in", and two buttons: "Put it on the wall" and "Try another photo".
- Under the tile, one line on what is kept: "Keeps: the cut-out drawing, with the show, until you remove it. The photo of the page is deleted at once."
- When it cannot work it says why and what to do next: nothing found on the page ("lumap could not find a drawing on that page. Try a darker pen, or move the slider."); no scan ("It will walk along the bottom of the surface you choose. Scan the room to let it use the shelves."); a photo that is not a picture is refused by the door with its reason.
- Undo: adding it is one undo step. Removing a walker is one undo step and brings it back.
- During a show: walkers keep walking; a new drawing is only added from the editor or an allowed phone, never by itself. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: "Take a photo with your phone" opens the phone's own camera on the remote page (Full and Room roles) and sends one photo through the door above.
- Words to update: `docs/design/library.md`, `docs/design/creatures-and-illusions.md` and `docs/interactive/phone-remote.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: a walker is a small moving shape on black; nothing flashes. It walks on ledges, not across where people stand.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a test photo of a drawing and presses "Put it on the wall", finds the source in the show, and Undo takes it out; the two under "Done when" (ten of twelve test photos cut out right with no slider; feet within 2 px of the shelf line). What needs
the rig is a card in `tryout/`, never a claim.

Split when taken.
1. From a photo on this computer: straighten the page, cut out, the preview, one walker on a ledge.
2. Legs or hop, several walkers that wave, the flipbook from a ruled page.
3. The photo from the phone.
4. "Draw something alive" from the folded-in idea (drawn in the dark with a torch, then it gets up): it uses the paint tracker, not a photo. Add it as a to-do of its own.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
