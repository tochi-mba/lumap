---
id: media-wake-the-painting
title: Project Media: Wake the painting, the real picture on your wall starts to move
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/wand.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: The real picture or poster already on your wall starts to move.

The moment: The printed sea in your own frame swells, slowly, and it is still paper when you walk
up and touch it.

How it works: Click the real picture in the wall photo. The scan has its image. lumap lights it
softly, exactly to its frame, and adds only the change in brightness between the image and a copy
moved by a few pixels. The eye gives that motion to the print (published as Deformation Lamps, see
`any-angle.md`, 4.2), and it works from every seat. Colour picks the motion: blue flows, green
sways, orange flickers, the rest breathes. The second thing you notice: every few minutes one
ripple crosses it, as if it were cloth. Music adds a ripple on the bar. No people needed; with no
scan it cannot run and says so. Kept: nothing new, only the scan's own photo.

Settings: Motion: auto, breathe, sway, flow, flicker (auto); Amount 1 to 6 px (3); Speed 0.25 to 2
(1); Hold still when someone moves (off).

Built from: `ScanData::photo`, `pick` in `crates/lumap-vision/src/wand.rs`,
`crates/lumap-vision/src/closeup/` for a sharper look, `crates/lumap-vision/src/align/`.

Hard part: It must sit within about 2 px of the print. Run the existing close-up and alignment
check on that one surface first. Glass reflects: if the scan saw glare there, say so. If the photo
is blurred, move only its large shapes.

Done when: a test shows the average light over one cycle is steady within 5 % and black outside
the frame; on the rig someone who was not told says it moves, from 3 m.

Size: medium. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `pick` is in `crates/lumap-vision/src/wand.rs`, the close-up in `crates/lumap-vision/src/closeup/`, the alignment check in `crates/lumap-vision/src/align/`. The scan's photo is kept by `ScanData` in `crates/lumap-session/src/scan/data.rs`. `any-angle.md` is `.claude/skills/lumap-show/references/any-angle.md`.

On a real bedroom wall. The printed sea in a real framed picture seems to swell. lumap lights the picture softly, exactly to its frame and black outside it, and adds only small changes of brightness; the average light stays steady. Up close it is still paper.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Wake the painting"; its picture: a framed picture of the sea with faint ripples.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then a click on the real picture in the wall photo.
- Under the tile, one line on what is kept: "Keeps: nothing new, only the scan's own photo."
- When it cannot work it says why and what to do next: no scan ("This needs a scan of the room: it works from the scan's photo of your picture."); glare on the glass ("The glass reflects the projector here. Try with the picture tilted a little, or choose another."); the fit is off by more than about 2 px ("lumap could not line up with the picture closely enough. Run the close-up on it first." with the button).
- Undo: adding it is one undo step. Removing it is one undo step.
- During a show: it moves by itself; with "Hold still when someone moves" on it stops while people move. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: it is the gentlest thing in the Library by design, a few per cent of brightness changing slowly ("flicker" is the one setting to hold under three changes a second, and the test must cover it). Soft light on a picture, at picture height.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, clicks a framed picture in a made-up wall photo, finds the source in the show, and Undo takes it out; the one under "Done when" (the average light over one cycle is steady within 5 % and black outside the frame), with "flicker" passing the flash count. What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-wake-the-painting.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
