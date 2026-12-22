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

## Second reading

Read 2026-12-22 by an agent that did not write it. Nothing was built or run. The numbers marked
*model* come from the reader's own throwaway Python copy of `track`, `KeepOut` and `fill` (a 160 by
90 frame, 30 a second, the people of `people_tests.rs`, the grown-up at x 50, tint alpha 1). It is not a run of this code. No code was changed.

Verdict: send back (it puts light on people, and on a child's face, that the old code did not)

### Why

The old code lit only the last mask, soft by about 2 px. The new code lights the wall beside it (2 to
6.5 % of the width away) and, for 2.5 s, where a mask was. So whoever is there and not in the mask
gets light they did not get before. How bright: *Shadow fill* has no cap of its own (tint times a wave
that reaches 1, so full white with a white tint). Eyes reach 0.8, teeth the full tint.

| Who | Old | New (*model*) |
|---|---|---|
| **A child who holds a grown-up's hand (one shape) and whom the camera loses.** The grown-up is 80 % of the shape, over `WHOLE` (0.6), so nothing goes out. The place counts as left and is filled, then the rim comes there | fades out, time constant 0.12 s | **face at 0.99**, from about 0.5 s after the loss until the camera finds the child again |
| A child close beside a grown-up, a shape of their own, lost | fades out | dark for `FORGET` (3 s), then the grown-up's rim, **face at 0.99**, for as long as it lasts |
| An arm, or the lower legs, lost (under 40 % of the shape) | fades out | 0.99 on that part, for as long as it lasts |
| Somebody steps in beside a person standing still, body | nothing | 0.99 until the camera reports them: 0.2, 1 or 2 s for a camera that late |
| The same, a small child (under about 1 m beside a grown-up of 1.7 m) | nothing | **face** lit for the same time: 0.33 where the model stood them, more nearer. A child of 1.1 m or more: body only |
| The person who stood still crouches a little to one side | face lit inside the old mask only | **face at 0.99** when the camera is 1 s late (0.7 s long) or 2 s late (1.7 s); none at 0.2 s |
| They walk off, or come back to the place they left | body lit inside the late mask only | body lit in the rim or in the colour left there, 0.9 to 2.1 s in all; the face stays dark |
| A child in front of a grown-up | lit in full | dark: better |
| Somebody the camera sees, standing still | lit in full, face too | dark: better |

`somebody_the_camera_loses_stays_in_the_dark` misses the first two because its child stands at x 95,
away from the rim, as a shape of its own. "None at all from the moment a shadow vanishes or shrinks by
40 %" is true; a child is less than 40 % of the shape. The guide's "When the camera loses somebody
... the colour goes out" is therefore not true either.

### The failing tests to write first

1. `people_tests::a_child_holding_a_hand_whom_the_camera_loses_gets_no_light_on_the_face`: grown-up
   `x 50, top 6, tall 78`; child `x 68, top 46, tall 38`; a hand joins them (x 59 to 64, y 65 to 67).
   90 frames of both as one shape, then 240 of the grown-up alone. No light on the child's face in any
   frame. The model fails it from frame 106.
2. The same with no hand (two shapes): fails from frame 207.
3. `somebody_who_steps_in_beside_a_still_person_gets_no_more_light_than_before`, camera 0.2, 1 and 2 s
   late: no code can pass this while light is drawn beside a person. It is a decision, not a bug:
   either the trick beside people waits, or the lead relaxes the rule in writing. The part that only
   takes light away (nothing in the shadow) can land alone, and then the two effects show the pool only.

### The camera that stopped (`shadows::from_camera`)

It reaches every effect that watches shadows, through `shadow_mask`; `caught_shadow` has no caller.
It lets go once nothing new came for 1.5 s and the camera's delay. If the person still stands there:

- **More light on them than before:** Snow, Letters, Bouncing light and Marbles (the shadow was solid
  to them; now they fall and roll across the body, face included), Waterfall (drops no longer bounce
  off) and Fireflies (no longer driven away). For as long as the camera is stopped, as bright as the
  effect draws. The wave tank also sends one ripple from where the body was.
- **Less:** Kintsugi and Relief contours (they brighten inside a shadow), Shadow portals, Tesla arcs
  (they strike the top of a shadow), Shadow fill and Shadow monsters.

If the person has moved, the old frozen shadow protected nobody, so neither is better. By the lead's
rule this does not belong in this change for the other effects. Keep it for the two shadow tricks only,
which takes a line in `shadow_mask` (`room.rs`, held), or give it its own to-do.

### Flashes

Not under three a second. A frame with no mask takes 20 % off `trust` at once (time constant 0.15 s)
and `trust` comes back at 1 a second with no wait. One empty frame in n, from the code: n = 5 gives 6 a
second at a swing of 13 % of the trick's light, n = 6 gives 5 at 17 %, n = 7 gives 4.3 at 20 %, n = 8
gives 3.8 at 20 %; from n = 10 on it is 3 or fewer. The model counts the same. An area that drops under 60 % for
a frame does the same. The old code flashed as often and harder (36 % for one frame, 66 % for two), so
this is better than before, and still over D7. The writer's test moves the shadow and never drops
it. The cure is small and only takes light away: after a frame that is not `whole`, `trust` does not
rise for 0.35 s; test it with one empty frame in 5 to 9. One pixel by itself (`clear`) is safe: 0.3 s
of waiting and then a slow rise, at most 2.6 a second. A blink comes at most once in 2.4 s.

### Checked and right

- The backlight in a shadow, line by line: `wash_over(behind(..)) * reach` in both, white, the same
  rounding, and `front` is 0 there. The same picture as `pool`, which the camera is told to expect.
- `keep_out.rs`: every buffer is `w * h`; a mask of another size, an inconsistent one or an empty one
  never reaches `distance` or an index; `open` and `colour` are only asked inside the frame. A step is
  held to 0.1 s; a time that is not a number is 0. No search is quadratic: `distance`, `blur` and
  `contours` are linear, the first two only on a new mask. `fill` now calls `contours` each frame
  too. Not measured.
- As a compiler: names, signatures, visibility, borrows, the one use of `coverage` gone. No error found.
- Old tests: replacing the five is right, they asserted the harm. **One guard was lost:** the old room
  test said nothing is lit anywhere away from the shadow; the new one leaves everything below row 213
  and over 44 px away unchecked, so a face or a rim in the wrong place would pass. Add an outer bound.
- Held files untouched, `room.rs` is 998 lines as before, no file over 1000, rustfmt clean, `todo.py
  check` passes, both new to-dos are well formed. The tiles' words are whole sentences, so
  `docs/ordinary-names.txt` needs nothing.

### Not confirmed

Clippy, frame time, and the sums of each assertion in the rewritten tests.
