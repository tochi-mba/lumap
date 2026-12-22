---
id: media-hands-on-the-cave-wall
title: Project Media: Hands on the cave wall, blown ochre round your real hand
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/gestures.rs, crates/lumap-vision/src/hands.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: Press your hand to the wall, red ochre is blown around it, and when you take it away your
hand is still there.

The moment: The shape of your own hand, bare wall in a cloud of red, the way people made them in
caves.

How it works: An open hand held still for a second starts the spray: specks of red light gather
round it for two seconds. The print is drawn from the 21 points the hand tracker gives, so it has
your proportions. The second thing you notice: everyone who came before is there too, flickering
as if by firelight, with the date beneath. Cover any old print with any hand and it warms to gold.
No hand models or camera: the shadow's outline is used, or prints are stamped from the app. No
people: the prints glow low. No music needed. Kept: the points and the date, with the show, until
cleared; no picture and no name, and prints are never matched to people.

Settings: Colour: ochre, charcoal, white (ochre); Prints kept 1 to 60 (30); Show dates (on);
Firelight 0 to 100 % (40).

Built from: `HandPose` in `crates/lumap-vision/src/gestures.rs`,
`crates/lumap-vision/src/hands.rs`, `crates/lumap-vision/src/paint/mod.rs`, `Seen::shadows`.

Hard part: A hand on a far wall is small in the camera's picture. Under about 40 px, fall back to
the shadow's outline, and refuse a blurred one kindly.

Done when: a test draws a print from known points within 3 px, and a new print never covers an old
one.

Size: medium. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `HandPose` is in `crates/lumap-vision/src/gestures.rs`, the hand tracker in `crates/lumap-vision/src/hands.rs`, the brushes in `crates/lumap-vision/src/paint/mod.rs`. `Seen::shadows` is not found by grep for `struct Seen` in `crates/lumap-vision`.

On a real bedroom wall. A hand-sized patch of bare wall in a cloud of red-ochre specks about 30 cm across, the specks gathering for two seconds. Older prints sit around it and flicker slowly like firelight, each with a small date under it. Ochre, not white: the brightest speck is a warm red.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Hands on the cave wall"; its picture: a red spray with the bare shape of a hand in it.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the surface to print on. A line on the wall and in the Library says "Hold your open hand still on the wall".
- Under the tile, one line on what is kept: "Keeps: where the points of each hand were and the date, with the show, until you clear them. No picture, no name."
- When it cannot work it says why and what to do next: no camera or no hand models ("lumap cannot see hands here. Stamp a print with a click instead."); a hand too small or blurred in the camera's picture ("Hold still a moment longer", then the shadow's outline is used); a hand that is not open and still does nothing, with no message.
- Undo: adding it is one undo step. "Clear the prints" asks first ("Remove all 12 prints? They cannot be brought back.") and is a danger button.
- During a show: prints can be made by anyone at the wall; clearing them is refused during a show. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: the firelight flicker is slow and small (hold it under three changes a second at any setting of "Firelight"), and the spray is aimed at the wall round a hand, not at a face.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, picks a surface and feeds the fake hand (`crates/lumap-vision/src/fake_hand.rs`), finds the source in the show, and Undo takes it out; the two under "Done when" (a print drawn from known points within 3 px; a new print never covers an old one), and a test that nothing kept holds a picture. What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-hands-on-the-cave-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
