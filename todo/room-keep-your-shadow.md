---
id: room-keep-your-shadow
title: New room effect: Keep your shadow, step away and it stays on the wall
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/scan/sync.rs, crates/lumap-session/src/room.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---
Two looks of one thing: glow-in-the-dark paint that keeps every shadow and slowly forgets it, and
a ring of light that closes and takes one pose. Build the paint first, because it needs no timing.

Pitch: Strike a pose while a ring of light closes round you, step away, and your shadow stays on
the wall.

The moment: Walking away from it. Ten seconds later it scratches its head, turns sideways and goes
to stand with the others.

How it works: Pool on. A ring shrinks for 4 s, which tells everyone to hold still. The catcher
takes the shadows as the middle of the last second of masks, then leaves those shapes unlit in the
pool: real darkness in real light, as soft as a shadow. Later each one thins through sideways,
walks out and joins a line along the longest ledge at a fifth of the size. At the end of the night
everybody who posed is there. Up to 12 people in one pose. The delay: the ring ends, the light
holds for as long as the camera lags, and people hold a pose that little bit longer without being
asked. No camera: the tile says it needs one. Shapes stay in memory and are forgotten when lumap
closes, unless the user keeps them with the show.

Settings: Countdown (2 to 8 s, default 4); how many are kept (0 to 60, default 30); whether they
walk off (on); pool colour.

Built from: `crates/lumap-vision/src/shadow.rs`, `ShadowPlay` in
`crates/lumap-vision/src/shadowplay.rs`, the leaning ledges.

Hard part: The camera sees the person as well as the shadow, and a camera far from the projector
sees them side by side. Ask for one step from the wall, keep the biggest joined shape, and stop
looking for people while dark shapes are up, because they read as people.

Done when: The kept shape matches the mask it was fed to 95 % and stays when the mask empties
(tests). On the wall somebody goes back to take a photo with their own shadow.

Size: medium. Wow: 5.

Also asked for as "Leave Your Shadow" (patterns solids), to fold in:

Kind: scenery. Goes on: the whole projector (needs a camera).

Pitch: The wall is glow-in-the-dark paint: it charges with light, goes dark, and your shadow is
still standing there after you have walked away.

The moment: You step aside and your own outline stays on the wall, then fades over a minute.

How it works: The wall fades up to white, says "hold still" with a closing ring, the camera takes
the picture, and the light fades down. Everywhere the light landed now glows green and dies away;
where a body blocked it stays dark. New poses lie over old, weaker ones, so a party fills the wall
with ghosts. Comparing the camera's picture with the scan's own white photo says which spots were
not lit, which is the easiest case there is for finding a shadow. No camera: it charges from a
phone torch or the controller's pointer, so you can write on it. No people: the shadows of the
room's own furniture are what remains.

Hard part: The phone may show the pose a second late, and the camera sees the body beside its
shadow. Hold the white until the camera has shown it, and ask people to stand close to the wall;
any spot that does not look like lit wall counts as shadow, so body and shadow join into one
shape.

Safety: one slow charge (half a second up, half a second down), never closer than 8 s apart.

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
for every effect. The catcher is `ShadowCatcher` in `crates/lumap-vision/src/shadow.rs` (253;
`stability()` at 302), the play-back `crates/lumap-vision/src/shadowplay.rs`, the camera's
shadows `Seen::shadows` in `crates/lumap-session/src/vision.rs`.

Tile: "Keep your shadow". Picture on the tile: a dark figure-shaped gap in a pool of soft light, with a thin ring closing round it.

On a real bedroom wall: the task says to build the paint first. Paint: the wall slowly charges to a soft
glow, a ring closes to say "hold still", the light fades down, and everywhere the light landed
glows green and dies away over a minute, except where a body stood: that stays dark, a shadow
with nobody in it. New poses lie over old, fainter ones. The ring version: the pool of light
stays on, the ring closes for 4 s, and the caught shadow stays as real darkness in the light,
then later walks off to stand small with the others on the longest ledge. It ends when taken
off; kept shapes are forgotten when lumap closes unless the person keeps them. Music: none
read. People: up to 12 in one pose.

UI/UX for this effect:
- Needs a camera for people. Without one the tile says so, and (the second write-up) the
  paint version still works: it charges from a phone torch or a controller's pointer, and the
  furniture's own shadows remain.
- The ring is the instruction; add words for the first few times, on the wall near the ring,
  small: "Hold still". Dropped after three catches.
- Settings, by these names: "Countdown" (2 to 8 s), "How many are kept" (0 to 60), "They walk
  off" (on/off), "Pool colour".
- "Take one now" on the panel (and the E key, a controller's trigger, and a phone's button on
  the Game tab) starts a countdown; otherwise it starts by itself when someone stands still.
- Keeping: shapes are black and white outlines in memory. The panel says "Shadows are
  forgotten when lumap closes." with a switch "Keep them with this show"; turning it on asks
  once: "The shapes of the people who posed will be saved in this show's file." "Forget all
  shadows" is on the panel and is undoable until the show is closed.
- The likely failure: the camera sees the body beside its shadow. The panel's hint: "Stand
  one step from the wall." After a catch that came out as two shapes, show it once.
- The closing ring's real progress comes from `room-caught-shadow-hold-still-ring`
  (`ShadowCatcher::stability`); until then the ring runs on the clock.

Safety, this effect: the paint version raises the wall to bright: one slow charge, half a second up and
half a second down, never closer than 8 s apart (the task's rule), and not full white: a
soft level that still casts a clear shadow. People are looking at the wall, with the projector
behind them, so the light is on their backs; never start a charge when the camera sees a face
turned to the projector at close range.

The same for every room effect, and so for this one:
- Found in Design, Library, filter "Room FX"; one click on the tile puts it on the whole wall
  (the section says FULL WALL) and Undo takes it off. It is also in the Effect list of a
  room source and in the command palette (`Ctrl+K`, by its name).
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
- a UI test in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` that clicks the tile,
  finds each new setting by its name and takes the effect off again with Undo;
- the contact sheet looked at by a person, and the frame time written down;
- on the real wall, the task's own "on the wall" line.

Split when taken:
1. The paint: charge, hold-still ring on the clock, afterglow with shadows left
   dark, poses lying over each other; the torch and pointer charge with no camera.
2. The ring that takes one pose into a lit pool (the 95 % match test).
3. Shadows that thin, walk off and line up on the ledge; "Keep them with this show".

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-keep-your-shadow.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/keep-shadow at c563f54b in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example keep_shadow_sheet, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Python look scored 4.3 of 5, lamps/party/nobody scenes never seen.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
