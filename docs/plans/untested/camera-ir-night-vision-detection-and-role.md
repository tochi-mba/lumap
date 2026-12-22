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

## Second reading 2026-12-22

Read, not built or run. The detector's arithmetic was ported to Python and shown made-up pictures (640 by
360, through 4:2:0 video colour); none came from a real camera. "After colour" is a colourful room for 30
seconds, then this picture.

| Picture | Pixels with a colour | Opened on it | After colour |
|---|---|---|---|
| Colourful room, also with coarse JPEG colour blocks | 100 % | No | No |
| The same room in grey | 0 % | Night vision? at 10 s | Night vision at 10 s |
| Grey concrete with detail, neutral or 2 % warm | 0 % | Night vision? at 10 s | **Night vision at 10 s, wrong** |
| White wall, red cushion over 0.7 % of it | 0.7 % | Night vision? at 10 s | **Night vision at 10 s, wrong** |
| White wall, red cushion over 2.8 % of it | 2.8 % | says nothing: No | stays No |
| White wall, red cushion over 6 % of it | 6 % | No | No |
| Only a projector showing blue | 100 % | No | No |
| Projector blue, then black and white, neutral camera | 100 %, then 0 % | - | **Night vision at 10 s, wrong**; gone 10 s after colour is back |
| Warm lamp, orange all over | 100 % | No | No |
| Warm lamp balanced to 4 %, clean | 67 % | No | No |
| The same with coarse JPEG colour (step 8) | 0 % | Night vision? at 10 s | **Night vision at 10 s, wrong** |
| Infrared, pink or green cast of 12 to 18 % | 100 % | **No, wrong** | **No, wrong** |
| Infrared, cast of 1.5 % | 0 % | Night vision? at 10 s | Night vision at 10 s |
| Infrared, strong brightness noise (sd 8 to 15), also in JPEG blocks | 0 % | Night vision? at 10 s | Night vision at 10 s |
| Infrared, colour channels noisy too, sd 0.5 | 0.2 % | Night vision? at 10 s | Night vision at 10 s |
| Infrared, colour channels noisy too, sd 1 or more | 22 % and up | **No, wrong** | **No, wrong** |

Which way each number errs: a higher `TINT` or `NONE` gives more false *Night vision*; a lower one lets
noise or a faint cast hide the infrared. A higher `BROAD` or a shorter `CHANGES_OVER` turns *Night vision*
into *Night vision?*. A longer `HOLD` only delays. None was changed: there is no real picture to set them by.

**Tint.** A camera that drops its colour in night mode sends its colour channels at the middle value, which
decodes to equal channels. A cast comes from one that keeps its colour on without its infrared filter. How
common that is cannot be said from this repository. Hue spread does not help: blue projector, warm lamp and
pink infrared all have one hue all over.

**What a false No costs.** Less than feared. The ring divides what it sees by the bare wall in the same
light, so a cast mostly cancels. By the ring's own formula a grey thing on a tinted picture stays under the
0.045 at which it is taken by itself, except a dark thing (60 against a wall of 180) under a strong cast
(Cr +15, Cb +8), at 0.053. That calculation leaves out noise, and the skin rule.

**A camera already in infrared.** At *Night vision?* the ring stays up with a note, grey is not taken by
itself, and *Take it as it is* is the person's own press: it asks already. Keeping the verdict in the hub
after the camera closes was left out: it would make each wrong *Night vision* above outlast the camera and
refuse the ring every time, to save a note. The to-do now says this first.

**Cost and thread.** `Night::watch` runs in `ensure`, on the frame loop. It returns at once until a second
has gone and a new picture has come; then it takes the shared picture (an `Arc`, the lock held for the
clone) and reads 576 pixels. A turned or cropped camera's picture is made once and shared, and the watch for
black (`dark.rs`) asks for the same one on every new picture, so no copy is added, except while filming at
the big size, where the usual-size picture may be made once a second for this. No open camera, no work. Not
timed.

**Beam dimming** uses no colour, skin rule or colour space beyond plain luma. But it compares with the
scan's photos, so "goes on" was wrong: infrared lamps that lift the wall by 18 levels or more make all of it
count as somebody, and the projector goes dark and may stay so. Safe for eyes, except where wall and person
are both burnt out. The guide and the to-do say so now; nothing in `beam.rs` was changed.

**The scan's colour photo.** The places the to-do named exist as written. One was missing:
`scan/dimming.rs` sets `white_color` again for a retaken photo. Added to the to-do's list; the code was
not changed.

**Read as compiler.** Names, types, visibility and borrows of the diff were followed, and nothing was found
that should fail. All callers of `night_vision` were read. No existing test was changed. Without the pill
calls the badge test finds 0 where it wants 2.

Fixed: both hover lines say what to do; one more made picture (blue light) and the words in the tests; the
guide on shadows, beam dimming and the projector-only room; the to-do.

For the lane, first:
`cargo nextest run -p lumap-sources --all-features -E 'test(/night_vision/)'`, then
`cargo nextest run -p lumap-app --all-features -E 'test(/night_vision|without_colour/)'`, then `cargo xtask docs`.
Most likely to fail to compile: the `show` closures passed as `&mut show` to `watch_room` in both app tests;
the tuple parameter of `name_and_status` in `camera_slots.rs`; the imports of `night_vision::tests`.

## The last reading 2026-12-22

Read, not built or run: commit 08c1a54f. It changes no product code but the two hover lines: neither
`scan/dimming.rs` nor `beam.rs` is touched by this branch, so what light reaches a person is as it was.
`retaken_white` already writes `white_color`; the commit only names that place in the to-do.

The blue picture was worked out in Python: all 576 points lit, all with a colour, so it is `COLOUR`. The
words the tests look for are in the lines.

**Changed:** one sentence above, which read as if code had been added, and the to-do, which now has the
lead's three decisions.

**Found, not fixed (can wait):** the hover line and the guide say to hold something with a strong colour in
front of the camera. In a grey room, where the badge says *Night vision?*, a thing that fills half of the
picture for ten seconds and is then taken away counts as colour that went all at once (`Night::take`,
`BROAD`), so the badge turns to *Night vision* wrongly and Borrow a Colour refuses until the picture has
colour again for ten seconds. Neither text says that the thing has to be held for ten seconds.
