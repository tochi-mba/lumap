# The scan says whether it is good enough: written, not built or run

Written 2026-12-22 without compiling or running anything. Part 1 of the to-do (the verdict) and
the numbers of part 2. The rest is on the to-do.

## Files changed

- `crates/lumap-session/src/scan/verdict.rs` (new): the limits, the verdict and its sentence.
- `crates/lumap-session/src/scan/session.rs`, `session_tick.rs`: what each projector's scan found
  out about itself is kept when its photos are taken.
- `crates/lumap-session/src/scan/verify.rs`: the closing check no longer calls a shift of under a
  pixel a moved camera, as the check of a stripe pair does not.
- `crates/lumap-session/src/scan/story.rs`: three accessors nobody called are gone.
- `crates/lumap-session/src/assistant_tools.rs`: the assistant judges by the same limits.
- `crates/lumap-app/src/editor/panels/scan/verdict_ui.rs` (new), `done.rs`, `mapped.rs`,
  `studio.rs`, `mod.rs`: the verdict on the results, the buttons, the numbers.
- `docs/rig/scan.md`, `docs/rig/scan-details.md`, `docs/reference/troubleshooting.md`,
  `docs/terms.json`, `CHANGELOG.md`. Site docs and the glossary not regenerated: run
  `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/verdict::tests/)'`: the word and the
  sentence for what was read, a moved camera, and what else went on.
- `cargo nextest run -p lumap-app --all-features -E 'test(/scan_verdict_tests/)'`: the results sheet
  for each word, the bright button, the numbers, *Use it anyway* and *Scan again*.
- Added to: `cargo nextest run -p lumap-session --all-features -E
  'test(/a_scan_through_a_camera_that_lags_like_a_phone_still_decodes/)'` (a whole scan through a
  fake camera keeps its checks and need not be done again), and to the test of shifts in
  `verify_tests.rs`: `cargo nextest run -p lumap-session --all-features -E 'test(/verify/)'`.
- To run because their screens changed:
  `cargo nextest run -p lumap-app --all-features -E 'test(/map_room|grey_depth|rig_menu|try_on_wall/)'`
  and `cargo nextest run -p lumap-session --all-features -E 'test(/preflight/)'`.

## To check by hand in the app

- The verdict line wraps well at the narrowest window, and its shape sits level with the word.
- The bright button is the only bright one for *Scan again*, also with found surfaces on offer.
- *Scan details* still fits beside the picture with the numbers in it.

## To check on the real rig

- A normal scan with the usual camera says Good. If it says Usable or Scan again, note the number.
- Nudge the camera by a few pixels near the end of a scan: it says the camera moved.
- An upright phone and an action camera say Scan again.

## Least sure of

- The limits 50 % and 85 % of the lit wall come from six drawn cameras. The share here is counted
  over the lit camera pixels, which may not be exactly how the bench counted its places.
- A single stripe pair marked as a moved camera is enough for Scan again. A pair is also marked so
  when its shift could not be measured, so this may be too strict.
- That the closing check stays quiet in the whole fake scan, and for a shift of half a pixel.
- That a button's fill reaches the test's output as a rectangle in the accent colour.
- That the framing check on the kept photos finds the light in very uneven rooms; where it does
  not, the verdict goes by the share of the projector's picture alone.

## Left on the to-do

The error map with a legend, the fold remembered open, the warning before the scan, the measured
time promise, a whole scan with a nudged camera as a test, and a verdict per projector visible
without picking it.
