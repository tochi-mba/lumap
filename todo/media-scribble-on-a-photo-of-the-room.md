---
id: media-scribble-on-a-photo-of-the-room
title: Project Media: Scribble on a photo of the room, and it appears on the real room when you save
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-sources/src/live_input/os.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---
Pitch: lumap opens a photo of your room in your own paint program, and whatever you draw on it
appears on the real room when you save.

The moment: You draw a moustache on the clock in the photo, press save, and the clock on the wall
has a moustache.

How it works: lumap copies the scan's camera photo and opens it in the program that opens
pictures. On each save it takes the old photo away from the new one, so only your ink is left, and
lays that over the room, where it lands on the very things you drew on. You can also send the
photo to your phone and scribble with its own pen. The second thing you notice: the lines wobble
gently, like hand-drawn film. No scan: it asks for one. No music or people needed. Kept: the ink
alone, with the show; the copy of the room photo is deleted when you finish. The photo goes to a
phone only if you press that button.

Settings: Wobble 0 to 100 % (30); Glow 0 to 100 % (30); Each save is a new layer, or one picture
(one picture).

Built from: `camera.png` in the scan folder, `SourceKind::RoomView` and `lay_over_room` in
`crates/lumap-session/src/room_view.rs`, `crates/lumap-sources/src/live_input/os.rs` to open the
program.

Hard part: Some programs change the size or squeeze the picture on save. Match the size, ignore
faint differences and lone specks, and thicken lines to 3 px.

Done when: a test scribbles on a photo, saves it as a JPEG, and gets back the ink with under 1 %
stray pixels; on the rig a circle drawn round the light switch sits round the light switch.

Size: small. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `SourceKind::RoomView` and `lay_over_room` are in `crates/lumap-session/src/room_view.rs`; opening a file in the person's own program is in `crates/lumap-sources/src/live_input/os.rs` (platform code stays there). The scan's `camera.png` is handled in `crates/lumap-session/src/scan/`. The card "Design on the room" is in `crates/lumap-app/src/editor/panels/steps/roomview.rs`. Unlike the other Project Media ideas it does not wait for `media-bring-it-to-life`; decide whether its tile goes under that header later or on the "Design on the room" card now.

On a real bedroom wall. A moustache drawn on the photo of the clock sits on the real clock: thin hand-drawn lines, thickened to 3 pixels, glowing a little and wobbling gently like drawn film.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Scribble on a photo of the room"; its picture: a photo of a room with a pen line on it, and the same line on the room.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then nothing more: the room's photo opens in the program that opens pictures on this computer. A line in lumap says "Draw on the photo, then save it. Your drawing will appear on the room." with "Send the photo to my phone instead" and "I have finished".
- Under the tile, one line on what is kept: "Keeps: your ink only, with the show. The copy of the room photo is deleted when you finish."
- When it cannot work it says why and what to do next: no scan ("This needs a scan of the room" with the button that starts one); no program opens pictures ("lumap could not open a paint program. Open this file yourself:" with the path and "Show in folder"); the program saved another size or nothing changed ("lumap found no new drawing in the saved photo. Draw with a strong colour and save again.").
- Undo: adding it is one undo step. Each save is one undo step, so Undo takes the last scribble off the room.
- During a show: it is for building a show; during a show a save changes nothing and the laptop says so. Nothing of the paint program is ever on the projector. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: "Send the photo to my phone instead" shows a code; the photo leaves this computer only when that button is pressed, as the to-do says.
- Words to update: `docs/design/library.md` and `docs/design/design-on-the-room.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: thin lines on black; the wobble is slow and small.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, (the test) writes a scribbled copy of the scan photo to the watched file as a paint program would, finds the source in the show, and Undo takes it out; the one under "Done when" (a JPEG save gives back the ink with under 1 % stray pixels), and a test that the copy of the room photo is gone after "I have finished". What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-scribble-on-a-photo-of-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs media-bring-it-to-life; added to depends.
