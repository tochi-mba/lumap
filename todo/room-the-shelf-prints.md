---
id: room-the-shelf-prints
title: New room effect: The shelf prints, a paper strip feeds out from under a real shelf
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(Room features)

Pitch: A strip of paper feeds out from under your real shelf, printing as it comes, hangs there,
is torn off, and flutters down to the next shelf.

The moment: It prints your name. Or the message that just arrived.

How it works: In the Room features list, *Print from here* stands beside *Put light here*. The
strip comes out exactly at the ledge line a row at a time, with a jerk for each row, curls at its
lower end, hangs straight down even when the ledge leans, tears at about ten rows and falls,
landing on a lower ledge if there is one. It prints words you type, notifications, the to-do list
or the song that has just started. It is a flat strip on the wall, right from every seat. The scan
is what gives it a ledge; without one the button is not there.

Settings: What it prints; width (120 to 360 projector px, default 240); how often (when there is
news, or every 1 to 30 min); printer sound (off).

Built from: `crates/lumap-app/src/editor/panels/steps/content_features.rs`, `put_light_on_feature`
in `crates/lumap-session/src/state/objects.rs` (a surface hung below the ledge in place of one on
it), and the words and fonts of the notification banner in `crates/lumap-sources/src/banner`.

Hard part: Words need a sharp place. Check the blur just under the ledge before offering it, and
keep letters at least 40 projector px high, which is about nine letters a row at the default
width.

Done when: Nothing is ever lit above the ledge line, every row can be read in a render, and the
strip hangs upright from a ledge leaning 10 degrees (tests).

Size: small. Wow: 4.

## Checked against the bar (2026-12-22)

Where it plugs in (seen by grep, 2026-12-22): a room effect is a variant of `RoomEffect` in
`crates/lumap-core/src/project/camera.rs` (`ALL`, `label`, `blurb`, `default_color`,
`needs_camera`). Being in `ALL` puts it in the Effect list and among the Room FX tiles
(`library_section` in `crates/lumap-app/src/editor/panels/steps/room.rs`), in the command
palette (`panels/command_palette.rs`) and on the contact sheets
(`crates/lumap-session/examples/room_fx_sheets.rs`). The drawing is a file in
`crates/lumap-vision/src/room_fx/` built on `fx_kit.rs` (edges round a point, afterglow,
easing, big moments); `crates/lumap-session/src/room.rs` runs it on the room thread at a third
of the projector's size, 30 times a second (`room/nature.rs` is the model for a simulation with
state). What it may read live is `LiveSignals` in `crates/lumap-session/src/room/signals.rs`
(lamps and controllers, trigger, beat, bar energy, the Simulated Wall's pointer) and the
camera's `Seen` in `crates/lumap-session/src/vision.rs`. Its tile picture is a drawing in
`crates/lumap-app/src/editor/panels/steps/room_previews.rs`, whose test wants one of its own
for every effect.

Name: "The shelf prints" (the button on the ledge row reads "Print from here"). Picture beside it: a shelf line with a strip of paper hanging from it, three rows of small marks on the strip, its end curled.

On a real bedroom wall: under a real shelf a strip of paper feeds out a row at a time, with a small
jerk for each row, printing as it comes. It hangs straight down, curls at its end, tears at
about ten rows and flutters down to the next shelf, where it lies and fades. Then the next
message prints. It prints only when there is something to print (or at the chosen pace) and
otherwise the shelf is bare. It ends, when taken off, by tearing the strip and letting it
fall.

UI/UX for this effect:
- This one is not a Room FX tile. It is offered where the task says: in the list "Light
  on the room's edges" (`crates/lumap-app/src/editor/panels/steps/content_features.rs`,
  `TITLE`), as a button "Print from here" on a ledge's row. `put_light_on_feature` was not
  found by grep under that name: find how a ledge row puts its light on (the rows' "Light on
  {}" buttons) and hang the strip's surface the same way.
- Without a scan there are no ledges and so no button; the list's own empty words apply.
- If the place under the ledge is too soft for words (the blur check), the button is greyed
  and says why: "Too blurry here for words. Try a ledge nearer the middle of the picture."
- Settings, by these names: "What it prints" (Words you type, Notifications, To-do list, The
  song that started), "Width" (120 to 360 px), "How often" (When there is news, or every 1 to
  30 min), "Printer sound" (off).
- Privacy: notifications on a wall can be read by everyone in the room. Choosing
  "Notifications" shows once: "Messages that arrive will be printed on the wall for everyone
  to see." with "Print them" and "Cancel", and it obeys the existing notification rules
  (quiet hours, do not disturb, hidden senders).
- Words too long for the strip wrap; a row holds about nine letters at the default width, so
  long words break with a hyphen and never run off the paper.
- Empty states: nothing to print ("Waiting for news"); the to-do list is empty ("Nothing on
  the list").
- Removing it is one Undo; "Tear it off now" clears the strip.

Safety, this effect: a pale strip is a block of light: keep the paper a dim warm grey with brighter
letters, not white. The jerk per row is a small movement, not a blink.

The same as for every room effect, except where it is found (see above: a button on a
ledge's row, not a Room FX tile):
- Adding it is one click and one Undo; it is also in the command palette (`Ctrl+K`, by its
  name).
- Settings sit in the content panel under the Effect list. The four shared ones are already
  there (`RoomTuning`: intensity, audio, clutter, camera); each setting named above that is new
  gets a labelled control (an accessible name for the UI tests) and a parameter address, so
  OSC, MIDI, cues and undo work with no extra code.
- It fades to nothing before the border of the picture (the one rule in
  `docs/design/room-effects.md`), stays off keep-dark clutter, and obeys the master and
  Blackout at once. In a live show it is content like any other: nothing of the editor goes on
  the wall.
- Safety: no more than 3 flashes a second anywhere (count them on drawn frames, the way
  `crates/lumap-sources/src/generator/flash_tests.rs` does for generators), never full white
  over a large area, and no bright light at head height where people stand.
- Frame time: under 8 ms for one frame at 640 x 360 (a third of 1920 x 1080) on the rig's
  laptop. Measure with `cargo run --release -p lumap-session --features test-sandbox --example
  room_fx_sheets -- <folder outside the repository> <effect> --jobs 1`, which prints how long a
  frame took in each scene, and write the figure in the change. It runs on its own thread, so a
  slow frame makes the effect less smooth, not the show.
- Left running all night it must not grow (memory, particles) or drift into a still, burnt-in
  picture.
- From the phone: nothing new here; starting it from the sofa comes with `remote-sofa-page`.
- Guide: a paragraph in `docs/design/room-effects.md`; a line in CHANGELOG.md; the name in
  `docs/terms.json` if it is a new word.

Done looks like, by the real way in (besides what the task already lists):
- a test in `crates/lumap-session/src/room/tests.rs` (or beside the effect) that runs it
  through `room_stage::Run` in every `Scene` (Silent, Beat, People, ThreeLamps, BlankWall): it
  draws something in each, nothing at the border, and never more than 3 flashes a second;
- a UI test (`ui_tests/room_edges_tests.rs` or `room_fx_tests.rs` as the model) that turns it
  on the real way (see above), finds each new setting by its name and takes it off with Undo;
- the contact sheet looked at by a person, and the frame time written down;
- on the real wall, the task's own "on the wall" line.

Split when taken:
1. The strip: feeds out at a ledge, hangs upright from a leaning ledge, tears and
   falls, printing typed words (the task's three tests).
2. What it prints from the app: notifications (with the consent), the to-do list, the song.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-the-shelf-prints.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
