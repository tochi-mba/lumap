# roomfx-tesla-arcs-stop-flickering: Tesla arcs strikes as eased events, under three flashes a second

**Not safe to ship yet.** This is a photosensitivity limit, and nothing here has been compiled or run:
the builds were stopped before the first one finished. The flash test must run and pass, and a second
agent who did not write the change must review it, before it is merged.

## Files changed

- `crates/lumap-vision/src/room_fx/arcs.rs`, `arcs_tests.rs` (the tests moved out of `arcs.rs`)
- `crates/lumap-vision/src/room_fx/light_kit.rs` (`Drive::pace`, `Drive::real_step`)
- `crates/lumap-session/src/room/light_fx.rs` (hands the source's speed over as `pace`)
- `docs/design/room-effects.md`, `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

None has been run. `cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`:

- `it_never_flashes_more_than_three_times_a_second_however_hard_it_is_driven`: the flash limit, at 24,
  30 and 60 pictures a second; held at full, hammered, and at 16 times the speed.
- `the_afterglow_fades_away_and_never_brightens_on_its_own`: the old one that pinned "Seventeen bolts a
  second", which was the fault. Rewritten to three to six strikes in two seconds.
- `a_strike_swells_strikes_again_fainter_along_its_path_and_dies_away`,
  `pulled_again_at_once_the_bolt_gets_brighter_and_no_flash_is_added`,
  `a_bolt_is_soft_bloomed_and_never_full_white`, `the_rooms_own_edges_catch_the_light_of_a_strike`,
  `camera_noise_is_no_hand_and_a_hand_in_noise_holds_still`, and the older ones, adjusted.

The way the app calls it: `cargo nextest run -p lumap-session --all-features -E 'test(/light_fx|moments_tests|big_moment/)'`.
Frame time: `cargo test --release -p lumap-vision arcs_frame_time -- --ignored --nocapture`.
Also `cargo clippy -p lumap-vision -p lumap-session --all-features --all-targets -- -D warnings` and
`cargo xtask docs` (the pages under `site/docs` are stale until it runs).

## To check by hand in the app

- Pictures and films: `cargo run --release -p lumap-session --features test-sandbox --example room_fx_sheets -- FOLDER room_arcs --jobs 1 --brightest`,
  and again with `--film 20`. Nobody has seen the new look.
- *Big moment now*, pressed fast: one bolt that gets brighter, no added flash.

## To check on the real rig

- A dark and a bright room, loud music, a held trigger, speed turned up: calm, never flickering.
- A raised hand draws a bolt; an empty noisy picture does not.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- Every number a test pins about the picture (alpha 242, whitest 150 to 225, more than 100 shades, the
  soft-to-core ratios, the light on the edge) was reasoned, not measured.
- `the_controller_draws_bolts_and_a_hand_joins_in` needs the seed to pick the hand within 450 pictures.
- `top_of` calls a hand solid at cells of 8 pixels at 640 wide: a thin arm far away may not count.
- The count is per picture of one source. Two surfaces with a Tesla arcs source each are not held together.
- Frame time is unknown, before and after. The bloom and two passes over the edges' glow are new work.

## Left on the to-do

Everything above, and: the hover line on *Intensity*, a new picture for the tile, a rating by somebody
who did not write it.
