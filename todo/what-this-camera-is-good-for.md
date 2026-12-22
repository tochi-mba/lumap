---
id: what-this-camera-is-good-for
title: lumap says what a slow camera is good for, and finds a controller through it
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-session/src/scan/beacon.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-session/src/state/game_input.rs]
depends: []
added: 2026-12-15
---
The words are one pure function from the delay to a verdict. The second half is finding the
controller with a camera that is seconds late.

The plan: What this camera is good for.

**What:** Plain words about speed, and each feature offers only what will feel good.
**Why the user would notice:** They stop blaming themselves for a laggy brush, and learn what
fixes it.
**How:** From the measured delay: under 0.25 s "Quick: everything works"; to 0.6 s "Fine for
painting and holding buttons"; to 2 s "Good for presence, zones and slow magic. Too slow to steer
a game"; above that "Very late, 4 s. Good for presence only." Show it on the camera's card and
beside each feature that cares, with one way out: *Use the laptop's webcam*, *Point with a
controller*, or *Try the phone by cable*, which measures both ways and shows the two numbers. Room
Breaker asks for hands only on a quick camera. **Find the controller** waits for the delay plus
0.5 s at both photos, blacks out the wall for them, compares only new pictures, off the drawing
thread, and flashes the light three times to tell it from anything else.
**Files:** `core` (one pure function: delay to verdict); `steps/camera.rs`; `steps/game.rs`;
`steps/room.rs`; `session/scan/beacon.rs`; `app/editor/live.rs`.
**Needs:** a delay, from a scan or from `what-the-camera-should-see` (done).
**Risk and fallback:** Never measured: say "Speed not measured yet" and offer to measure. Grey
nothing out on a guess.
**Done when:** Tests: the verdict at 0.1, 0.4, 1.6 and 4 s; a controller is found through a drawn
camera 3 s late with a film playing.
**Size:** small to medium. **Value:** 4. **Sure:** 5.

What is wrong: **Finding a controller cannot work through a slow phone. Seen in the code; the
effect suspected.**
- The lit photo is taken after 380 ms and the search gives up 2 s after the light goes on
  (`session/scan/beacon.rs:18` and the `LitWait` step). The phone was measured 1.5 to 4 s behind.
  Any other change of 2 to 2400 pixels on the wall may be taken for the light first, because the
  wall is neither blacked out nor taken away.
- It compares whole pictures on the drawing thread, again each frame, even if the camera has sent
  no new one.

What is wrong: **Finding a controller is timed for a camera without delay, and can use another
camera's scan.** Seen in the code: `scan/beacon.rs:17-19` waits 320 and 380 ms and gives up after
2 s, although the phone's delay may be known; the message then blames the light.
`map_hit_to_location` (246-268) never asks which camera the scan belongs to; the game pointer does
(`state/game_input.rs:66-69`).

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved. Read from the code on
2026-12-15, before the camera worker's changes were merged, and not run on the rig: line numbers
may have moved. The sums for the patchwork come from a made-up model, not from real pictures.

Where it lives, checked 2026-12-22: the camera's card is
crates/lumap-app/src/editor/panels/steps/camera.rs (`card`, `scan_card`) with camera_slots.rs;
the game card is steps/game.rs; steps/room.rs holds the room effects and paint; finding a
controller is crates/lumap-session/src/scan/beacon.rs with tests in beacon_tests.rs;
crates/lumap-app/src/editor/live.rs; the game pointer is
crates/lumap-session/src/state/game_input.rs. UI tests: crates/lumap-app/src/editor/ui_tests/
camera_tests.rs and game_tests.rs. `what-the-camera-should-see` is no longer on the list, so a
measured delay exists. Guide: docs/rig/camera.md and docs/rig/phone-camera.md.

UI/UX, added to the words above:
- Where: one line on the camera's row in Rig, Camera, and the same line beside each thing that
  cares (hand painting, Room Breaker, zones). Same function, same words everywhere.
- The four verdicts are given above. Each carries its number for the expert at the end, in
  seconds ("1.6 s behind"), never in milliseconds and never the word "latency" or "lag".
- Each "too slow" line has exactly one button with the way out: *Use the laptop's webcam*,
  *Point with a controller* or *Try the phone by cable*. After *Try the phone by cable* the card
  shows both numbers side by side ("Wi-Fi 1.6 s, cable 0.3 s") and keeps the better.
- Not measured: "Speed not measured yet." with **Measure it** (a few seconds, says so). Nothing
  is greyed on a guess.
- A feature that is too slow is not hidden and not blocked: it says the line and still lets the
  person try. Blocking on a wrong measurement is worse than a laggy brush.
- Find the controller: while it looks, the wall goes black for the photos (say on screen
  "Finding your controller: the wall goes dark for a moment"), the controller's light flashes
  three times (slow flashes, well under 3 a second), and the result is words: "Found it, by the
  shelf." or "Could not see the controller's light. Hold it up facing the camera and try again."
  Never blame the light when the camera was simply late. It must not start in a live show
  (greyed with "Stop the show first").
- Verdicts are text, not a coloured dot; every button has an accessible name.
- Phone remote: the verdict line is shown where the phone is the camera.
- CHANGELOG under Changed.

Done looks like, added: a UI test sets a fake delay of 1.6 s and reads the verdict on the Camera
card and beside Room Breaker by name, with the one button; the beacon test with a camera 3 s
late runs through the real session tick, not the pure function alone.

Split when taken:
1. The pure function from delay to verdict, and the line on the camera's card and beside each
   feature.
2. Finding the controller through a late camera (waits, black wall, new pictures only, off the
   drawing thread, three flashes, the right camera's scan).
3. *Try the phone by cable* with the two numbers.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-what-this-camera-is-good-for.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: Find the controller 'blacks out the wall' in what-this-camera-is-good-for and locate_one(id) runs 'with the wall dimmed' in game-lamp-games; both are scan/beacon.rs. One behaviour: say which.
