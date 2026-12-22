# camera-ir-night-vision-detection-and-role: a camera that switches to infrared has a badge, and jobs that go by colour say so

Nothing here has been compiled or run. Nothing here changes what a projector shows, and no field was
added to the show file.

## Files changed

- `crates/lumap-sources/src/camera_hub/night_vision.rs` (new), `camera_hub/mod.rs`, `camera_hub/fakes.rs`
  (a made-up room for the tests of two crates).
- `crates/lumap-app/src/editor/panels/steps/camera_light.rs`, `camera.rs`, `camera_slots.rs`: the badge.
- `crates/lumap-app/src/editor/borrow_ring.rs`, `panels/steps/borrow_colour_ui.rs`,
  `crates/lumap-session/src/borrow_ring.rs`: Borrow a Colour refuses, or adds a note.
- `crates/lumap-app/src/editor/panels/scan/place_by_light.rs`: it says it cannot tell the patches.
- `docs/rig/camera.md`, `docs/rig/action-camera.md`, `docs/design/library.md`, `docs/terms.json`,
  `CHANGELOG.md`. The glossary and the `site/docs` pages need `cargo xtask docs`.

## How it decides

Once a second it reads 576 pixels of the newest picture. No lit pixel with a colour (at most 1 %), in a
picture with something to see in it, is grey; 3 % is colour. A state changes after ten seconds. Grey is
*Night vision* only when colour over half the picture went within 15 seconds. All other grey is
*Night vision?*. Black, burnt out and bare flat pictures change nothing.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-sources --all-features -E 'test(/camera_hub/)'`: six new in
  `night_vision::tests`: made pictures (a room in colour and in grey, black, a bare wall, one coloured
  thing, grain), the hold, the grey room, dusk, the hub with a stepped camera, the words. The rest are
  neighbours that must stay green.
- `cargo nextest run -p lumap-app --all-features -E 'test(/night_vision|without_colour|place_by_light|borrow_ring/)'`:
  `a_camera_that_goes_over_to_night_vision_has_a_badge_until_colour_is_back`,
  `a_camera_in_night_vision_lends_no_colour_and_the_card_says_why`,
  `a_camera_without_colour_is_not_said_to_miss_the_patches`.

Each needs names the old code does not have. Taken alone: without the badge calls the first app test
counts none; without the check in `tick_borrow` the ring stays up; without the arm in `watch_words` the
old sentence comes.

## To check by hand in the app

- Rig, the Camera card and an extra camera's row: the badge fits the narrow panel beside *on*.
- Point a webcam at a grey wall for a minute: no badge, or *Night vision?*, never *Night vision*.

## To check on the real rig

- `ZC_M11` camera, room light on, *Look through it*, then light off: *Night vision* about ten seconds
  after the picture goes grey. Light on: gone about ten seconds after colour is back.
- Open the same camera with the room already dark: *Night vision?*.
- Is its night picture really without colour, or tinted? A tinted one gets no badge.
- Borrow a Colour while the badge shows: the ring goes down and the card says why.
- Look through a colour webcam in a very dim room and turn the lamp off: a camera that drops its
  colour at once would be called *Night vision* wrongly.

## Least sure of

- The numbers (`TINT` 4, `NONE` 1 %, `BROAD` 50 %, `CHANGES_OVER` 15 s) come from how video is coded, not
  from pictures of real cameras.
- What it can get wrong: a camera turned within seconds from a colourful room to a perfectly neutral grey
  scene with detail in it is called *Night vision* until ten seconds of colour. Borrow a Colour refuses
  meanwhile; *Pick a colour* still works.
- The hub forgets what it knew when nothing uses the camera. After Borrow a Colour refuses and the camera
  closes, its button is back; the next try starts at *Night vision?*, where the ring calls the thing grey
  and does not take it by itself. *Take it as it is* would take grey.
- The check runs on the frame that asks for the camera, as the hub's other watches do; the to-do wanted a
  worker. It is 576 pixel reads a second.
- The two app tests drive the hub at made-up times ahead of the real clock, between real frames: read as
  safe because every watch subtracts with `saturating_duration_since`.
- In the badge test the show's camera and the extra row are the same camera, so that two badges are
  counted.

## Left on the to-do

- The choice saved with the camera (show file), the scan's photo and matching (other crews' files, with
  the exact places), the hint before a scan, dark-room jobs, tinted night pictures.
