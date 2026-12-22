---
id: media-something-behind-the-wardrobe
title: Project Media: Something is behind the wardrobe, any picture peeks round your real furniture
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/depth.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

The smallest of this group, so it is the one that proves Bring it to life.

Pitch: Pick any picture and it hides behind your real furniture, peeks round the edge, and ducks
when you move.

The moment: You catch it looking at you, you turn your head, and it is gone. It comes back
somewhere else.

How it works: The scan knows the upright edges where furniture stands in front of the wall. The
cut-out is drawn on the wall side only, so the real edge slices it. It slides out a third of the
way, looks, and goes back. Movement in the room makes it duck. The second thing you notice: if
everyone stays still for three minutes it comes right out and tiptoes to the next hiding place. No
camera: it keeps its own time. No scan: it peeks over the edges of the chosen surface. Music: it
bobs on the beat. Kept: only where your picture is on the disk.

Settings: Shyness 0 to 100 % (60); Size 5 to 60 % of the wall's height (25); Every 5 to 120
seconds (20); Hiding places: all, or the ones I tick (all).

Built from: `steps_proj` and `relief` in `crates/lumap-vision/src/room_fields/mod.rs`,
`crates/lumap-vision/src/depth.rs`, `RoomMotion`, the shared `cutout.rs`.

Hard part: From the side there can be a strip of bare wall between the furniture and the picture.
Use only edges with a thin shadow strip beside them, and never let the picture stop short of the
edge. With a late phone camera it reacts late, so make it look startled.

Done when: a render shows not one lit pixel on the furniture side; a test shows it gone within
half a second of movement being reported.

Size: small. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built; it is the treatment that proves `media-bring-it-to-life`. `relief` and `relief_grad` are fields in `crates/lumap-vision/src/room_fields/mod.rs` and `steps_proj` is used in `crates/lumap-vision/src/reach_tests.rs`; depth steps are in `crates/lumap-vision/src/depth.rs`; `RoomMotion` is in `crates/lumap-session/src/vision.rs`. The shared `cutout.rs` does not exist yet.

On a real bedroom wall. A cut-out picture about 50 cm tall (25 % of the wall's height) slides a third of the way out from behind the real edge of the wardrobe, on the wall side only, so the wardrobe's edge slices it. It looks, and goes back. Not one lit pixel falls on the wardrobe.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Something is behind the wardrobe"; its picture: a face peeking round the edge of a wardrobe.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the picture that hides.
- Under the tile, one line on what is kept: "Keeps: only where your picture is on the disk."
- When it cannot work it says why and what to do next: no scan ("It will peek over the edges of the surface you choose. Scan the room to let it hide behind furniture."); no furniture edge found ("lumap found nothing to hide behind. Choose a surface instead."); no camera ("It will keep its own time. With a camera it ducks when you move.").
- Undo: adding it is one undo step. Removing it is one undo step.
- During a show: it peeks by its own clock or the camera; nothing else changes. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: it slides, it never flashes; it lives on the wall beside furniture, at the height of the furniture's edge, and is dim enough to be a surprise, not a glare.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a test picture, finds the source in the show, and Undo takes it out; the two under "Done when" (no lit pixel on the furniture side; gone within half a second of movement being reported). What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-media-something-behind-the-wardrobe.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
