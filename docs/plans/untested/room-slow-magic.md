# Warm trail: the arithmetic of a glow that stays behind people

**LIGHT WHERE PEOPLE ARE. Never written first: a second agent must read this against the source, and
it must be built and its tests run, before it lands.** Written 2026-12-22, not built or run. It is
the pure part only: nothing calls it, so it puts no light on any wall today.

## Files changed

- `crates/lumap-vision/src/warm_trail.rs` (new): `WarmTrail`, `Watch`.
- `crates/lumap-vision/src/warm_trail_tests.rs` (new).
- `crates/lumap-vision/src/lib.rs`: one line, `pub mod warm_trail;`.
- `todo/room-slow-magic.md`: rewritten to what is left of Warm trail.
- `todo/room-leans-to-people.md`, `todo/room-hold-to-wake.md`, `todo/room-echo-line.md` (new): the
  other three effects.

## Tests written

All run by `cargo nextest run -p lumap-vision warm_trail`:

- `somebody_who_turns_back_is_never_lit_however_late_the_camera_is`: a drawn camera picture through
  `shadow::mask` and `to_projector`, 0.2, 1 and 2 s late, told or not told how late.
- `somebody_who_comes_back_is_lit_only_until_the_camera_has_seen_them`
- `a_mask_or_a_camera_that_comes_and_goes_never_makes_a_flash`: nine rates, one flash a second at
  most, counted on the drawn pictures against a tenth of an ember's own light.
- `a_trail_cools_over_the_time_it_is_set_to_at_any_frame_rate`
- `no_tint_is_brighter_than_the_backlight_of_a_shadow`
- `with_no_camera_a_warm_spot_wanders_and_a_camera_takes_over_from_the_dark`
- `a_mask_of_another_size_puts_the_trail_out`

The numbers were chosen with a throwaway Python copy of the arithmetic (not the Rust; its grain was
random, and it took the shadow straight from the drawing). Light on somebody who turned back: 0 at
all three delays. With the delay left out of the distance the same walk was lit, so the test can
fail. Somebody who comes back was lit for 8, 32 and 62 pictures of 30 a second at 0.2, 1 and 2 s.

## To check by hand in the app

Nothing yet: no part of the app reaches it.

## To check on the real rig

Once it is wired: whether the glow is visible at all at this brightness, whether it stays off a real
person who turns round, and whether a trail that waits until people are far off is worth having with
a phone 2 s late.

## Least sure of

- `WALK`, 0.8 of the picture's shorter side a second, takes the picture to be 1.5 m high. In front
  of a smaller picture people cross more of it in a second, and somebody who runs is faster.
- With the camera 2 s late nothing glows while anybody is in the picture. That is the rule at work,
  and it may be too little of an effect.
- **Somebody who comes back into the picture stands in the glow until the camera sees them**, up to
  its delay and a quarter of a second. Nothing can know sooner; the light is held as low as the
  backlight of Shadow fill (`WASH`) for that reason. Whether that is low enough is a judgement.
- A shadow the camera misses for more than a second lets the glow come up on somebody, slowly.
- Over a bright picture an ember is laid at up to half opacity, so it can also darken what is there.
- Frame time was not measured: one distance transform a frame while anybody is seen, and a sine for
  each glowing pixel, at 640 x 360. The limit is 8 ms.
- Clippy on the indexed loop in `step`.

## Left on the to-do

A person cannot reach it. The wiring needs `room.rs` and `autoshow/mod.rs`, which others hold:

- `crates/lumap-session/src/room.rs`, `render_room_effect`: the last arm becomes
  `| RoomEffect::Fireflies` and `| RoomEffect::WarmTrail => {}`.
- `crates/lumap-session/src/room.rs`, `backlit`: add `| RoomEffect::WarmTrail`, only if it is
  decided to lay the backlight (step 3 of the to-do).
- `crates/lumap-core/src/autoshow/mod.rs`, `room_slug`: `RoomEffect::WarmTrail => "warm-trail",`.

All of that lands together with the variant, or nothing compiles. The setting *Cools over* is the
show file and was left out on purpose.

## Changelog line

None: a person can notice nothing yet.

## Second reading

By an agent that did not write it. Read against the source; nothing built. The walks were run again
in a Python copy written from the Rust.

- **The distance** is a share of the shorter side, the same every way and measured from the shadow
  inside the picture. With the writer's numbers nobody who turns back is lit at 0.2, 1 and 2 s, and
  with the delay left out they are (109 pictures), so the test can fail. **But the walk is too
  slow:** a shadow moves faster than its person (1.5 times is what beam dimming's to-do takes), and
  in an upright picture the shorter side is the width. At 1.5 of the shorter side a second somebody
  who turns back is lit for 12 to 17 pictures with the camera 0.2 to 1 s late. New to-do:
  `warm-trail-keeps-off-a-fast-shadow`.
- **The edges:** nothing is kept off the picture's edge once the mask is empty, so somebody who
  comes in is lit for 8, 32 and 62 pictures at 0.2, 1 and 2 s. The writer says so; it is a choice
  about light on people that the lead should make knowingly.
- **An empty mask is taken for nobody.** Somebody who stands still while the show goes black behind
  them loses their shadow in the mask, and the glow comes up on them. The same from a part the
  camera does not see. New to-do: `warm-trail-dark-where-nobody-could-be-seen`.
- **The cap:** the tint is cut to 0..1 and NaN reads as 0 before it is used, so the light it adds is
  no more than the backlight's for any tint, blended either way. It is not the backlight's rule,
  though: that one adds nothing over a wall already as bright, and this adds up to 0.3 of what is
  left. Over a lit picture the sum is therefore brighter than `WASH`.
- **Flashes:** a place needs 1 s clear before each rise, whatever the mask or the camera does, so it
  goes on and off less than once a second. The limit is three.
- **The loop in `step`:** every list is as long as the picture, and the distances are only taken from
  a mask of the same size, so no index is out of bounds. A mask of another size puts it all out.
  A step of 0 or NaN leaves the last light standing: the caller must not feed those.
- **The late camera that is never asked `stale`:** true (`from_camera` in room/shadows.rs), and
  written both on the to-do and on `step`. Added to the to-do: a missing scan or mask is a mask of
  no size too, not `None`, which would start the wandering spot.
- **The three new to-dos** are well formed (`todo.py check`), with no circle in `depends`.
- **Nothing calls it:** one `pub mod` line in `lib.rs`, no other use in any `.rs` file.

Fixed: words only (a warning on `WALK`, the to-do's traps and `depends`).

To watch when it compiles: clippy pedantic; the time of the walk test (eight walks of 600 pictures);
frame time at 640 x 360, not measured by anybody.

LIGHT AND PEOPLE: built and tested before it lands.

Verdict: ready for the lane, with doubts (it may be built and tested as arithmetic that nothing
calls; it must not be wired before the two new to-dos are done).
