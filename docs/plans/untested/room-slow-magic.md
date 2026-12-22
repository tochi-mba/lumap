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
