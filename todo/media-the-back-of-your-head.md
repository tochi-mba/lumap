---
id: media-the-back-of-your-head
title: Project Media: The back of your head, a door that mirrors you from behind
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-vision/src/motion.rs, crates/lumap-core/src/geom.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: A door becomes a mirror that shows you from behind, walking up to yourself.

The moment: You step closer to check your hair and see the back of your own head.

How it works: The camera stands behind you and faces the wall, so its picture is exactly what a
mirror must not show. lumap cuts you out against the empty room it has been watching and stands
you in the door, feet on its lower edge, with a thin light frame on the door's real edges. The
second thing you notice: the door in the mirror is a mirror too, with a smaller, later you in it.
Leave, and your reflection leaves a few seconds after. No people: the empty room. No scan: a plain
framed picture on the chosen surface. No music needed. Kept: nothing; a few seconds of pictures in
memory.

Settings: Delay 0 to 5 seconds (0.6); Lingers after you leave 0 to 10 seconds (3); Your size 60 to
120 % (100); Mirrors within mirrors 0 to 3 (2).

Built from: `SourceKind::Camera` and `Tile::Camera`, `crates/lumap-sources/src/camera_hub/mod.rs`,
`shadow::expected`, `crates/lumap-vision/src/motion.rs`, `crates/lumap-core/src/geom.rs`.

Hard part: In a dark room the camera sees little. Ask for one lamp; when the picture is still too
dark, draw you as a black shape with a lit rim. The mirror must never show its own light, so the
door in the camera's picture is always replaced.

Done when: a test feeds a person crossing and gets the person alone, upright, and stable after
1,000 frames with no growing glow; on the rig three people laugh without being told.

Size: medium. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `SourceKind::Camera` and `Tile::Camera` are in the Library already (`crates/lumap-app/src/editor/panels/steps/content.rs`), the camera's one stream in `crates/lumap-sources/src/camera_hub/mod.rs`, `expected` in `crates/lumap-vision/src/shadow.rs`, motion in `crates/lumap-vision/src/motion.rs`. It must take the hub's stream and never open a second one.

On a real bedroom wall. A door with a thin frame of light on its real edges, and in it a person seen from behind at life size, feet on the door's lower edge, walking up to themselves. Inside, a smaller door with a smaller, later person.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "The back of your head"; its picture: a door-shaped mirror showing a person from behind.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the door (a surface).
- Under the tile, one line on what is kept: "Keeps: nothing. A few seconds of pictures in memory, gone when it stops."
- When it cannot work it says why and what to do next: no camera ("This needs a camera behind you, facing the wall. Choose one in Rig."); the camera does not see the wall ("The camera must stand behind you and see the door."); too dark ("Turn on one lamp. Until then you are drawn as a dark shape with a lit edge.").
- Undo: adding it is one undo step. Removing it is one undo step.
- During a show: the camera's picture of people is on the wall, so the tile says so before it is added ("This shows the camera's picture of the room on the wall"), and the "Camera on" mark (`crates/lumap-app/src/editor/panels/camera_pill.rs`) is up while it runs, with its button that turns the camera off. It follows whatever the show's rules say about the camera. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. The camera being in use is said in words in the status line, as for other camera content.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md` and `docs/rig/camera.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: the door in the camera's picture is always replaced, so the mirror never shows its own light and cannot build up a glow (the 1,000-frame test). Somebody looking into this mirror has their back to the projector, so its light is not in their eyes; keep the frame of light thin.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none. The cut-out of a person from a camera picture is the heavy part: state its time for one picture and at how many pictures a second it runs.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks the door surface with a fake camera running, finds the source in the show, and Undo takes it out; the one under "Done when" (a person crossing comes out alone, upright, and stable after 1,000 frames with no growing glow), and a test that removing it leaves no picture in memory or on disk. What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-back-of-your-head.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
