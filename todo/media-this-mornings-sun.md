---
id: media-this-mornings-sun
title: Project Media: This morning's sun crosses your wall again at night
status: open
priority: 3
area: library
files: [crates/lumap-session/src/camera.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/photo.rs, crates/lumap-sources/src/sequence.rs, crates/lumap-core/src/sun.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---
Pitch: At night, the patch of sunlight that crossed your wall this morning crosses it again, in
the same place, in under a minute.

The moment: Eleven at night, curtains shut, and the sun comes in: the real shape of your window,
sliding over the real shelf where it was at breakfast.

How it works: By day the scan's camera takes one picture a minute. lumap keeps only how much
brighter each spot is than the room around it, and takes the middle value of five minutes, so
people walking past leave no trace. At night that light goes back through the scan's map and lands
where it fell. The second thing you notice: the shadow of the plant on the sill crosses too. Grey
day: it plays the sunniest day it has. No scan or no day recorded yet: it draws nothing and says
"Recording. Come back tonight." No music or people needed. Kept: small maps of light, never a
photo, for seven days; roughly 20 MB a day (an estimate).

Settings: Record the daylight (off until switched on); Day: today, or the sunniest this week
(today); Length 20 seconds to real time, twelve hours late (45 seconds); Warmth 0 to 100 % (60).

Built from: `median` in `crates/lumap-session/src/camera.rs`, the scan's photos and maps in
`crates/lumap-session/src/scan/data.rs`, `crates/lumap-vision/src/photo.rs`, the `Sequence` player
in `crates/lumap-sources/src/sequence.rs`, `crates/lumap-core/src/sun.rs` for day and night.

Hard part: Webcams change their own exposure all day. Compare each spot with the rest of the same
picture, never with the last one. If the camera moved since the scan, do not record, and say so. A
USB webcam suits this; a phone will get hot.

Done when: a made-up day with a moving patch, exposure jumps and a person crossing plays back with
the patch within 3 px and no person in any kept map.

Size: medium. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `median` is in `crates/lumap-session/src/camera.rs`, the scan's photos and maps in `crates/lumap-session/src/scan/data.rs`, `crates/lumap-vision/src/photo.rs`, the frame-folder player in `crates/lumap-sources/src/sequence.rs`, day and night in `crates/lumap-core/src/sun.rs`. It records through the hub's one camera stream for hours, so it must give the camera up to anything else that asks for it. Unlike the other Project Media ideas it does not wait for `media-bring-it-to-life`.

On a real bedroom wall. At eleven at night, a window-shaped patch of warm light slides across the wall and over the real shelf where the sun was at breakfast, in 45 seconds, with the plant's shadow in it.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "This morning's sun"; its picture: a bright window shape lying across a dark wall and shelf.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the switch "Record the daylight". It is off until the person turns it on, and says what that means: "lumap will look through the camera once a minute during the day and keep only where the light fell. No photo is kept."
- Under the tile, one line on what is kept: "Keeps: small maps of light, never a photo, for seven days (about 20 MB a day)."
- When it cannot work it says why and what to do next: no day recorded yet ("Recording. Come back tonight."); no scan ("This needs a scan of the room"); the camera moved since the scan ("The camera has moved, so today is not being recorded. Scan again."); a grey day ("Today was grey. Playing the sunniest day this week."); the disk is nearly full (recording stops and says so).
- Undo: adding it is one undo step. "Delete the recorded days" asks first and cannot be undone; the question says so.
- During a show: playback is a cue or a button. Recording pauses while a show runs, because the projector lights the wall, and the tile says "Not recording during the show". Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. That the camera is being used all day is shown in the status line in words, with "Stop recording" beside it.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md` and `docs/rig/camera.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: a slow patch of warm light; a person crossing during the day leaves no trace, which the made-up-day test proves. This is a camera looking at a bedroom all day, so the privacy words above are part of the feature, and the change gets a reviewer who did not write it.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none. Recording is one picture a minute; state the time of one and that playback is a held frame folder.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, turns on "Record the daylight" with a fake camera and a made-up day, finds the source in the show, and Undo takes it out; the one under "Done when" (a made-up day with a moving patch, exposure jumps and a person crossing plays back with the patch within 3 px and no person in any kept map), and a test that no photo file is ever written. What needs
the rig is a card in `tryout/`, never a claim.

Split when taken.
1. Recording: the maps of light, the seven days, the privacy words, the made-up-day test.
2. Playback through the scan's map onto the wall, with its settings.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-this-mornings-sun.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs media-bring-it-to-life; added to depends.
