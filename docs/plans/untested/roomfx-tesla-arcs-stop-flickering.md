# roomfx-tesla-arcs-stop-flickering: Tesla arcs strikes as eased events, under three flashes a second

**Not safe to ship yet.** This is a photosensitivity limit, and nothing here has been compiled or run:
the builds were stopped before the first one finished. The flash test must run and pass, and a second
agent who did not write the change must review it, before it is merged.

## Files changed

- `crates/lumap-vision/src/room_fx/arcs.rs`, `arcs_tests.rs` (the tests moved out of `arcs.rs`)
- `crates/lumap-vision/src/room_fx/light_kit.rs` (`Drive::real_dt`, `Drive::real_step`)
- `crates/lumap-session/src/room/light_fx.rs` (hands over the real seconds, and holds every Tesla arcs of the room to one gap)
- `crates/lumap-session/src/room/signals.rs`, `room.rs` (`LiveSignals::at`, the frame's real time)
- `docs/design/room-effects.md`, `CHANGELOG.md`

## Tests written (name, and the exact command that runs them)

None has been run. `cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`:

- `it_never_flashes_more_than_three_times_a_second_however_hard_it_is_driven`: the flash limit, at 24,
  30 and 60 pictures a second; held at full, hammered, and at 16 times the speed.
- `the_afterglow_fades_away_and_never_brightens_on_its_own`: the old one that pinned "Seventeen bolts a
  second", which was the fault. Rewritten to three to five strikes in two seconds, fainter ones counted.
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
- Frame time is unknown, before and after. The bloom and two passes over the edges' glow are new work.

## Left on the to-do

Everything above, and: the hover line on *Intensity*, a new picture for the tile, a rating by somebody
who did not write it.

## Second reading 2026-12-22

By an agent that did not write the change. Nothing was compiled or run in Rust. The timing and the
drawing were ported to Python (`scratchpad/arcs-review/m.py`, not in the repository), and every "model"
number below comes from that port, not from the tests.

**What was checked**

- A strike and each fainter one after it pass the same gate (`strikes_due`: `since_rise >= GAP`, reset by
  both). One strike is up to three rises, 0.4 s apart, so any one second holds at most three (0, 0.4,
  0.8). The model gives 3 at 24, 30 and 60 pictures a second: held, hammered, at 2 and 16 times the speed.
- Every way in (intensity, sound, beat, trigger, lamp, hand, big moment, cue, OSC, phone) reaches the arcs
  through `Drive` and so through that gate. In the app the real seconds are an `Instant` difference, at
  most 0.1 s a frame. A stopped, backward or broken clock gives 0 and no strike; a sleep gives one.
- The only `Drive` literal for these effects outside tests is in `light_fx.rs`; tests use `..Drive`.
  `None` for `real_dt` means the effect's own time, so a caller that plays it fast must give `real_dt`.
- The old code struck about 17 times a second in the old test, so "three to five in two seconds" un-pins
  the fault. With the gap counted in the effect's own time the model gives 5 flashes at twice the speed.
- Brightness: the core stops at 235 of 255 and the bloom adds at most 0.85 of what is left, so opacity
  and blue stop at 252 and red at about 218: never full white over black. By estimate, the bright part
  of a big moment is a few per cent of the picture. Another layer under it can still add up to white.

**What was wrong and is fixed**

- *The slider flash.* The intensity and the colour were applied to the whole glow every frame, so an
  intensity or colour that jumps (OSC, a cue, a phone) flashed the wall whatever the gate said: 6 a second
  in the model. A strike now keeps the colour and strength it was struck with; the strength may fall once
  it has swelled. The model gives 3.
- *Two sources on one wall* (5 a second in the model with two). Every Tesla arcs drawn for the wall now
  shares one gap, on the wall's own clock (`may_flash`). A strike within 0.05 s of another joins it, so
  `/show/moment` still flashes as one. This also covers a source rebuilt when its scan changes, whose own
  gate starts open.
- `Drive::pace` became `Drive::real_dt`, spelled exactly as on `worktree-agent-acd4528e44497b3b2`.
- Tests that the model says would have failed: the count of new bolts (2 for that seed, 3 wanted), the
  search for fainter strikes (it took the first swell for one), the opacity limit 242 (246 in the model;
  now 252, which is worked out above), and "at least 12 flashes" (11 held at full; now counted in strikes).
- The flash test also counts every strike, however faint, and runs at twice the speed and with jumping
  sliders. The limit of 3 is unchanged. New tests: the clock, two sources on one wall, the shared gap.

**Not decided by reading**

- The limit is for Tesla arcs alone. Another effect or a video on the same wall is not counted with it:
  that is the one limiter at the output (decision D7), which does not exist yet.
- Frame time, the look, and the pixel ratios in `a_bolt_is_soft_bloomed_and_never_full_white` (the model
  gives 2.3 where the test wants over 2) and `the_rooms_own_edges_catch_the_light_of_a_strike` (not modelled).
- These fixes were written by the second reader, so nobody but their writer has read them.

**For the lane**

Run first, in this order:

1. `cargo check -p lumap-vision -p lumap-session --all-features --all-targets`
2. `cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`
3. `cargo nextest run -p lumap-session --all-features -E 'test(/light_fx|moments_tests|big_moment|signals/)'`
4. `cargo clippy -p lumap-vision -p lumap-session --all-features --all-targets -- -D warnings`, then `cargo xtask docs`

Most likely to fail to compile: the closures handed to `worst_flashing` several times (`arcs_tests.rs`,
they must be `Copy`); the `may` closure passed on through `render_when` to `strikes_due` (`arcs.rs`,
`light_fx.rs`); the `(*from..from + 30).contains(i)` references in the two-sources test (`light_fx.rs`).

Do not run the writer's `rel.sh`: it adds modules to `room_fx/mod.rs` and puts the file back only if it
gets to its last line, and what it puts back is the copy it took. Run
`cargo test --release -p lumap-vision arcs_frame_time -- --ignored --nocapture` for the frame time and the
`room_fx_sheets` commands above for the pictures.

`room.rs` is at 999 of 1000 lines.

With `worktree-agent-acd4528e44497b3b2` (room-effect clocks): the writer's commit alone conflicted in
`light_fx.rs` (the `Drive` literal) and `light_kit.rs` (the field, its default and beside `step`). Both
branches now add the same `real_dt` lines and `git merge-tree` reports no conflict. After merging both,
`Drive::real_step` can become `self.step().min(self.people_step())`, and `RoomArcs::watch` should take
`drive.people_step()`, since a hand moves in real time.

## Last reading 2026-12-22

Commits 3122ca42 and 2095d893, by an agent that did not write them. Read, not built and not run in Rust.
No code changed.

- **At most three rises in a second.** New strikes and fainter ones pass the same gate, so any two rises are
  at least 0.4 s apart. Four rises span three gaps, 1.2 s, which no one-second window holds; the limit would
  break only at a gap of 1/3 s or less. The last rise of a strike is 0.8 s after its first, and the next
  strike may begin at 1.2 s. `GAP` and `FLASH_GAP` are both 0.4 s.
- **`real_dt: None`.** One production caller fills this `Drive` (`light_fx.rs`) and it always passes `Some`.
  The sheets (`room_stage.rs`) go through it too, at 1/30 s a frame. Only unit tests leave `None`, at the
  effect's own speed. `None` cannot see a speed, so a new caller that plays faster must pass `Some`.
- **The shared gap.** `FLASHED` is one static for the whole process, not one per wall. Nothing resets it but
  a restart; a rebuilt source meets the same gap. The windows of one wall show the one frame a source's
  thread drew, so they cannot get a gap each. Two lumap processes on one wall are not held together.
- **252.** The core is 0.92 x 255 + 0.5, cut to 235; contacts and edges are fainter and the brighter wins.
  Both blur kernels sum to 1 and a cell's lifted light is at most 1, so the bloom is at most
  0.6 + 0.25 = 0.85 of the 20 left: 235 + 17 = 252. The bound is exact. The limit on white (225) is unchanged.
- **The model.** `m.py` follows the gate, the strikes, the kept look and the bloom as written now. It leaves
  out the edges' afterglow, the hand and the clutter mask. Run again: 3 at 24 and 30 pictures a second in
  every case; without the kept look 5 and 6, without real time 5 to 12. One to three sources with uneven
  frame times, 0.2 s stalls included, sharing one gap: 3.
- **Tests that fail without the second reader's fixes**, by the model: the jumping sliders, two sources on
  one wall (5). The clock test and `real_step`'s use a field the older code has not, so they do not compile
  there; the shared-gap test tests a new function.

Left: switching *Respect clutter* back and forth from outside still hides and shows a lit bolt at once, past
the gate. That is for the one limiter at the output (D7).
