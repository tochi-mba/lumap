# Shadow fill and Shadow monsters keep light off people

Written, not built or run. Light and people: a second agent reads it, and it is built and tested,
before it lands.

What it does: neither effect draws in a shadow any more. *Shadow fill* is a breathing rim beside
somebody who stands still, and colour where they were. *Shadow monsters* is eyes and teeth beside
them. One new module, `shadowplay/keep_out.rs`, decides where light may go, and errs on dark:

- not in the shadow, nor within 2 % of the picture's width of it;
- not above a line under the lowest head (the top 35 % of a shape and 6.7 % of the width), **across
  the whole frame**. A head that walks sideways while the camera is late stays above that line, and
  a shape that lost its head puts the line lower;
- only where nobody was for 0.3 s, then slowly;
- none at all from the moment a shadow vanishes or shrinks by 40 %, until 3 s after one was given up;
- the rim and the faces only round people who stand still;
- only on wall lit enough for the camera to see a shadow on it.

The backlight in the shadow is as it was. Dimming it there would make the camera read the dark
patch as more shadow.

## The to-do's claims, read against the code at 8f95c5cd

- True: `fill` and `face` draw inside the mask (`shadowplay.rs:345`, and `face` through `over`, `:438`);
  the eyes are at 22 % from the top (`:524`) and pure white (`:532`). Line numbers in the to-do
  (252, 414, 421) are old.
- True: the mask is the projector pixels in shadow (`room.rs:647` `shadow_mask`, not 609;
  `room/shadows.rs:23`).
- True: no `room_catalogue`; the words are `blurb` in `crates/lumap-core/src/project/camera.rs:315`.
- True: `catch-a-still-shadow` is not on the list. It is in the app as `Seen::caught`, and nothing
  calls `caught_shadow`.
- False: "3 cm" and "10 cm" cannot be measured: a scan has no metres (`scan/room3d.rs:35`). They are
  shares of the width, worked out for a picture 1.5 m wide.
- False: "`docs/room-effects.md`: update to match". It is only a page that says it moved.
- Too weak: a test on the mask alone does not protect a face from a late camera. Added tests check
  drawn people, not the mask.
- Found: a camera that froze kept its last shadow for ever in `shadows::from_camera`. It is let go
  now, for every effect that uses shadows (Snow, Letters and the others too).

## Files changed

- `crates/lumap-vision/src/shadowplay/keep_out.rs` (new)
- `crates/lumap-vision/src/shadowplay.rs`: both effects draw through it; `coverage` is gone (only
  tests used it).
- `crates/lumap-vision/src/shadowplay/people_tests.rs` (new), `shadowplay/tests.rs`
- `crates/lumap-session/src/room/shadows.rs`: a stopped camera has no shadows.
- `crates/lumap-session/src/room/tests.rs`
- `crates/lumap-core/src/project/camera.rs`: the words on the two tiles.
- `docs/design/room-effects.md`, `tryout/still-shadow-with-a-late-phone-camera.md`
- `todo/`: this one's note, and two new ones.

## Tests written

`cargo nextest run -p lumap-vision shadowplay`:

- `people_tests::nothing_but_the_backlight_is_ever_in_a_shadow_at_any_age_of_it`
- `people_tests::a_camera_a_second_and_a_half_late_puts_no_light_on_a_face`
- `people_tests::somebody_the_camera_loses_stays_in_the_dark`
- `people_tests::a_shadow_that_jumps_about_never_makes_the_light_flash_more_than_three_times_a_second`
- `tests::the_fill_is_a_soft_rim_beside_the_shadow_and_never_in_it`
- `tests::the_fill_comes_in_softly_holds_through_a_dropped_frame_and_fades_away`
- `tests::colour_fills_the_place_somebody_leaves_and_fades`
- `tests::a_monster_has_eyes_and_teeth_beside_the_shadow_that_blink_and_fade`
- `tests::a_face_glides_when_its_shadow_shakes_and_changes_sides_when_it_runs_out_of_room`
- rewritten in place: `tests::what_a_shadow_effect_draws_never_reads_as_a_shadow_itself`,
  `tests::with_a_camera_watching_the_backlight_is_under_everything`

`cargo nextest run -p lumap-session room::`:

- `room::tests::shadow_fill_and_monsters_draw_beside_the_shadow_and_never_in_it`
- `room::tests::a_camera_s_shadow_gets_no_light_and_a_camera_that_stopped_puts_the_trick_out`
  (through `render`, with a scan and a camera's report)
- unchanged, and worth watching: `room::border_tests`.

**Old tests replaced, because they asserted the harm**: light inside the shadow, white eyes in it.
They are `a_shadow_fills_softly_in_the_tint_at_its_opacity`,
`the_fill_fades_in_holds_through_a_dropped_frame_and_fades_away`,
`a_monster_has_eyes_and_teeth_that_blink_and_fade`,
`eyes_and_teeth_are_cut_to_the_shadow_and_glide_when_it_shakes` and
`shadows_fill_and_monsters_draw_inside_the_shadow_only`. The reviewer should agree to that.

The arithmetic was copied into a throwaway Python script and the tests' scenes were worked there:
no trick light on a face or in a shadow in any frame, at most two flashes a second. That script is
not a run of this code. That the tests fail on the old code was reasoned, not run.

## To check by hand in the app

- Simulated Wall with *Shadow fill*: dragging shows colour under and behind the brush, not in it.
- The tiles' words fit. The tiles' little drawings still show a filled figure and eyes in a shape
  (`panels/steps/room_previews.rs`).
- Frame time: `room_fx_sheets --film 20` before and after, 8 ms at a third of 1080p. The new cost is
  a distance transform for each new mask and a pass over the frame.

## To check on the real rig

`tryout/still-shadow-with-a-late-phone-camera.md`, with a second person watching faces.

## Least sure of

- **A person the camera has not reported yet is lit like the wall.** Somebody who steps in beside a
  person who stands still can walk through the rim or a monster's face for as long as the camera is
  late. If they are much shorter than that person, it can reach their face. No code can see them
  sooner. So in that spot there is light where there was none before this change.
- **A late camera lets a body, not a face, be lit** when somebody starts to walk into their own rim.
  Before, the whole shape was lit all the time.
- A child in front of a grown-up makes one shape: the line then follows the grown-up's head, and
  the child's face is protected by the shadow and its 2 % only.
- Places the camera cannot see count as empty (see the second new to-do).
- Pictures under 1.5 m wide get less than 3 cm and 10 cm.
- With both arms high and the legs out of the picture, the line may not reach the chin. The face is
  in the shadow all the same.
- Noise: a real mask whose box jumps more than 1.5 % of the width keeps the rim away.
- `with no backdrop` (the Simulated Wall, or the first second of a camera) the wall counts as lit.
- Clippy pedantic was judged by eye.

## Left on the to-do

- `shadow-monsters-grow-and-copy-you`: horns, tail, the late copy, the music.
- `shadow-light-knows-delay-and-blind-spots`: what the camera cannot see, and its delay. It needs
  `room.rs`, which others hold. This change needs no line in a held file.
- The tiles' pictures, the site's HTML, What's new.
- Two projectors on one spot: said in the code, not done.

## Changelog line

Under Changed: *Shadow fill* and *Shadow monsters* now draw beside your shadow and where it was,
never in it, so the light no longer lands on people's faces; old shows with them look different.
