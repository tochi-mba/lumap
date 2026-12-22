---
id: media-the-film-leaks-out
title: Project Media: The film leaks out, its light spills over the furniture around it
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/live_input/spout.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: A film plays on the wall and its light spills over the real furniture around it.

The moment: The train goes past on screen and its light runs along the shelf, the lamp and the
door frame, out of the picture.

How it works: The colours at the film's rim reach outward. The sides of real things that face the
film take that colour, and their edges catch it. When the picture pans, the light on the edges
runs the same way. It works with your own films, GIFs, the camera, and the picture of a program
that shares itself through Spout, so a game on your monitor can light the room round the monitor.
The second thing you notice: near things light first and far ones a moment later. No scan: a soft
glow round the surface. Music and people are not needed. Kept: nothing. It never takes a picture
from a program that has not shared it, and does not work round copy protection.

Settings: Reach 10 to 100 % of the wall (50); Strength 0 to 100 % (50); Edges or glow 0 to 100 %
(60 towards edges); Follow the motion, on or off (on).

Built from: `SourceSet::frame` in `crates/lumap-sources/src/source_set.rs`, `RoomFields`
(`edge_dt`, `relief_grad`), `crates/lumap-sources/src/live_input/spout.rs`.

Hard part: Films flash. Cap how fast the spilled light may change, and allow at most three large
changes a second whatever the film does. Keep a dark gap beside the film so it does not look
washed out.

Done when: a film with a red left rim lights only the left in red; a black and white strobing film
never gives more than three changes a second outside the film.

Size: medium. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `SourceSet` is in `crates/lumap-sources/src/source_set.rs`, the room's fields (`edge_dt`, `relief_grad`) in `crates/lumap-vision/src/room_fields/mod.rs`, Spout in `crates/lumap-sources/src/live_input/spout.rs` (native on Windows only; it cannot be run in this container).

On a real bedroom wall. A film on the wall with a dark gap of a few centimetres round it. Beyond the gap the sides of the shelf, the lamp and the door frame that face the film take the colour of the film's nearest rim, dimly, and their edges catch it. When the picture pans, the light on the edges runs the same way.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "The film leaks out"; its picture: a film on a wall with its colours on the furniture beside it.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the film, GIF, camera or shared program to leak.
- Under the tile, one line on what is kept: "Keeps: nothing."
- When it cannot work it says why and what to do next: no scan ("It will be a soft glow round the surface. Scan the room to let it light the furniture."); the content chosen is a still picture ("A still picture gives a still glow. Choose a film to see it move.").
- Undo: adding it is one undo step. Removing it is one undo step.
- During a show: it follows the film by itself. Its light stays inside the projector's picture and off the places the scan marks keep-dark (`keep_dark` in `crates/lumap-vision/src/room_fields/mod.rs`). Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- This is the one treatment that can flash, because films do. The spilled light may change at most three times a second whatever the film does, and its brightness is capped (never full white outside the film); the strobing-film test under "Done when" is the proof. Spill is never drawn on a keep-dark place.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none. It reads the film's rim every frame: do that on a small copy of the frame and state the time.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a film already in the show, finds the source in the show, and Undo takes it out; the two under "Done when" (a film with a red left rim lights only the left in red; a black and white strobing film never gives more than three changes a second outside the film). What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-film-leaks-out.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
