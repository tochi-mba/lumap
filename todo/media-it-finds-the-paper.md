---
id: media-it-finds-the-paper
title: Project Media: It finds the paper, your picture jumps onto any blank sheet you put up
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/vision.rs, crates/lumap-app/src/editor/placed_check.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: Put up any blank sheet of paper and one of your photos or films jumps onto it, square to
its edges.

The moment: A friend asks "what if I put one here?" and presses a sheet to the wall. A soft beam
sweeps the room, crosses the paper, stops, and a holiday appears on it, exact to the edge.

How it works: When something moves and then stops, a narrow beam crosses the wall for two seconds
while the camera looks. Anything four-cornered and paler than it was in the scan is a new sheet. A
thin light then runs round it and is measured, to correct the corners. Tall sheets get tall
photos, and films take the biggest sheet. The second thing you notice: take a sheet down and its
picture flutters to the floor. No scan: the tile offers one. Nobody in the room: pictures change
slowly and the beam rests. Music is not needed. Kept: each sheet's four corners, with the show; no
camera picture.

Settings: Photos and films (a folder or a choice); Seconds per picture 5 to 300 (30); Look for
paper when something moves, or only when I press (when something moves); Brightness 20 to 100 %
(70).

Built from: `find_surfaces` in `crates/lumap-vision/src/find/mod.rs`, `outline.rs`
(`line_offsets`, `corrected`), `RoomMotion` in `crates/lumap-session/src/vision.rs`, the
white-then-black check in `crates/lumap-app/src/editor/placed_check.rs`.

Hard part: A sheet leaning on a shelf stands in front of the wall, so the scan's map is wrong
there. Trust the map only for a first guess, then correct by the measured line, twice. A late
phone camera is fine: the beam waits until the camera shows it, as a scan does.

Done when: a made-up room with three added sheets and one white cupboard finds the three and not
the cupboard, within 2 projector px; on the rig a new sheet has its picture within 8 seconds.

Size: large. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `find_surfaces` is in `crates/lumap-vision/src/find/mod.rs`, `line_offsets` and `corrected` in `crates/lumap-vision/src/outline.rs`, `RoomMotion` in `crates/lumap-session/src/vision.rs`, the white-then-black check in `crates/lumap-app/src/editor/placed_check.rs`.

On a real bedroom wall. An A4 sheet pressed to the wall. A soft beam about a hand wide crosses the wall once in two seconds, at low light. A thin line of light then runs once round the sheet, and a holiday photo appears on it, exact to its edges, at 70 % brightness.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "It finds the paper"; its picture: a sheet of paper on a wall with a photo on it and a beam passing.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the photos or films to use ("Choose photos" or a folder).
- Under the tile, one line on what is kept: "Keeps: the four corners of each sheet, with the show. No camera picture."
- When it cannot work it says why and what to do next: no scan ("This needs a scan of the room" with the button that starts one); no camera ("This needs a camera to find the paper"); a sheet not found ("lumap did not find a new sheet. Press Look for paper once it is up and nobody stands in front of it."); the camera was moved since the scan ("The camera has moved. Scan again.").
- Undo: adding it is one undo step. Removing a sheet's picture is one undo step.
- During a show: the search beam crosses the whole wall, so during a show it never runs by itself: "Look for paper" is "only when I press", and pressing it during a show is refused with the reason. Sheets already found keep their pictures. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. "Look for paper" is a button as well as the automatic way, so it never depends on moving about.
- Phone remote: a "Look for paper" button for the Full and Room roles would let a person press it from where the sheet is; small, and may wait for a later change.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: the beam is soft, slow and dim, sweeps once, and rests while the camera sees somebody in its path, so it does not cross a face. The outline light runs once.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a folder of test photos, finds the source in the show, and Undo takes it out; the made-up room under "Done when" (three sheets found, the white cupboard not, within 2 projector px), and a test that the beam does not start during a show. What needs
the rig is a card in `tryout/`, never a claim.

Split when taken.
The to-do says large, so:
1. Finding new four-cornered pale things against the scan, in `crates/lumap-vision` with the made-up room.
2. The beam, the measured correction of the corners, and a photo on one sheet.
3. Several sheets, tall and wide, films on the biggest, and a sheet taken down.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-it-finds-the-paper.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
