---
id: media-the-photo-lets-its-light-in
title: Project Media: The photo lets its light in, a door panel becomes the window in your holiday photo
status: open
priority: 3
area: library
files: [crates/lumap-core/src/sun.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: Your holiday photo fills a door panel like a window, and its sunshine falls on the real
shelf beside it.

The moment: You follow the patch of light on the shelf back to the sun in your own photo.

How it works: The photo is split into far, middle and near, which drift very slightly. The
brightest part of its sky sets the colour and side of the sun, and a window-shaped patch of that
light lies across the wall and bends over what stands off it. It follows the clock: long and amber
in the evening, dark with a few lit stars at night. The second thing you notice: a bird crosses
the sky in the photo, and a moment later its shadow crosses the patch on your shelf. No scan: the
patch lies flat beside the surface. No people or music needed. Kept: the split photo, with the
show, until the piece is removed.

Settings: Light into the room 0 to 100 % (60); Follow the clock (on); Drift 0 to 3 % (1); Window
bars: none, one, four panes (four).

Built from: `RoomFields` (`relief_grad`, `edge_dt`), `crates/lumap-core/src/sun.rs`, the surface's
own outline, `installer/fetch-models.ps1` if a depth model is added.

Hard part: The split. Ship first with a simple one by height (sky, middle, ground), which suits
most landscapes. A small depth model could come later; its licence, its size and whether lumap's
model runner can run it are all unchecked. Keep the drift small, because depth only looks right
from one seat and the patch of light looks right from all of them.

Done when: a render of three landscapes shows no torn edges at 3 % drift; the patch moves and
warms with the hour in a test.

Size: medium. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. The sun by the hour is in `crates/lumap-core/src/sun.rs`, the room's fields in `crates/lumap-vision/src/room_fields/mod.rs`. A depth model is not needed for the first change and none is shipped (`installer/fetch-models.ps1` lists what is).

On a real bedroom wall. A holiday photo fills a door panel like a window with four panes. Beside it, on the real shelf and wall, lies a window-shaped patch of warm light at about 60 %, bending over what stands off the wall, long and amber in the evening.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "The photo lets its light in"; its picture: a photo as a window, and its patch of sunlight on a shelf.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the photo.
- Under the tile, one line on what is kept: "Keeps: the photo split into far, middle and near, with the show, until you remove it."
- When it cannot work it says why and what to do next: a photo with no sky (the patch takes the photo's average colour and the tile's hover says "No sky found: the light is the photo's own colour"); no scan ("The patch will lie flat beside the surface. Scan the room to let it bend over the shelf.").
- Undo: adding it is one undo step. Removing it is one undo step and deletes the split photo.
- During a show: it follows the clock by itself, slowly. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: the patch is warm and held at 60 % by default, the bird's shadow crosses slowly, and the drift is 3 % at most.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a test landscape, finds the source in the show, and Undo takes it out; the two under "Done when" (three landscapes with no torn edges at 3 % drift; the patch moves and warms with the hour). What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-photo-lets-its-light-in.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
