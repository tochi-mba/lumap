# paint-recentre-the-controller

Written 2026-12-22, not built, not run. Only `rustfmt` has read the code.

The to-do asked for a button on the controller. It was there: a stick pressed in puts the aim in the
middle, while painting too. So no press was added. What was wrong was the line it drew on the way.

## Files changed

- `crates/lumap-core/src/pad_pointer.rs`: a pointer counts how often it was put back in the middle, and
  its spot carries the count.
- `crates/lumap-session/src/state/pad_pointer_state.rs`: paint lifts the pen when that count has moved
  on; `recentre_controllers` for the button; `paints_with_controller`.
- `crates/lumap-app/src/editor/panels/steps/room.rs`: *Recentre* under the controller's paint controls,
  and the hint.
- `crates/lumap-app/src/editor/live_gamepad.rs`, one line: controllers are read in Design too when the
  show has controller paint. Before, a trigger did nothing there.
- `CHANGELOG.md`, `docs/rig/controllers.md`, `tryout/controller-gyro-radial-menu-and-grab.md`. Site docs
  not regenerated: run `cargo xtask docs`. No line in `whats-new/0-16.md`: it has no 0.16.1 heading yet.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/a_recentred_aim_starts_a_new_line|a_show_paints_with_a_controller/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/recentre_on_the_paint_panel/)'`
- Neighbours: `cargo nextest run -p lumap-core --all-features -E 'test(/pad_pointer/)'`,
  `cargo nextest run -p lumap-session --all-features -E 'test(/pointer_state|lamp_placing|spatial_grab/)'` and
  `cargo nextest run -p lumap-app --all-features -E 'test(/room_fx|lamp_placing|a11y/)'`

## To check by hand in the app

- The hint and the button at the narrowest inspector.
- Design, with a show that has controller paint opened straight there: the trigger draws.

## To check on the real rig

- Step 2 of the try-out sheet `controller-gyro-radial-menu-and-grab`: a stick pressed in while the
  trigger is held, then the button.

## Least sure of

- The one line in `live_gamepad.rs` has no test of its own: only what it asks (`paints_with_controller`)
  has. Tests keep the real controllers off (`keep_awake`). With it, controllers light up and answer
  in Design in such a show, as they do on the other pages.
- `L3` and `R3` are free otherwise: no rule can name them, no game, grab or default menu key uses them.
  Only somebody who sets a wall menu's button to `L3` or `R3` themselves gets both, as before.
- The aim still moves by one frame's turn on the press itself, so a fast swing starts a hair off.
- The button moves every controller's aim, also one that somebody else is drawing with.

## Left on the to-do

The mark in the middle of the wall (projector output), *Controller* greyed out in Design until a
controller was read elsewhere, and a lamp that shares its number with a player. Both of the last
two were read in the code, not tried.
