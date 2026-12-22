# The scan says whether it is good enough: written, not built or run

Written 2026-12-22 without compiling or running anything. Part 1 of the to-do (the verdict) and
the numbers of part 2. The rest is on the to-do.

## Files changed

- `crates/lumap-session/src/scan/verdict.rs` (new): the limits, the verdict and its sentence.
- `crates/lumap-session/src/scan/story.rs`, one line in `session_tick.rs`: what each projector's
  scan found out about itself is kept when its photos are taken. `adopt.rs`: forgotten for a
  projector whose new scan was not taken in.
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

## Second reading

Read 2026-12-22 by someone who did not write it, against the source. Nothing was built or run;
`rustfmt --check` is clean on every changed Rust file.

**Verdict: ready to build.** Not of the never-written-first class: no light, no Blackout, nothing
saved, no show-file field.

Checked: names, signatures, imports, borrows and visibility of every hunk; the three removed
accessors (`suspect_pairs()`, `verify_disabled()`, `closing_check()`) have no user in the
workspace; no file over 1000 lines (`done.rs` 978); the bench numbers behind 50 % and 85 % are in
the notes of `todo/scan-bench.md` (12.7, 30.4, 89.9, 96.8, 99.3, 99.5 %); the person and
`assistant_tools.rs` both go through `verdict::judge` and `verdict::FAINT`, and no second copy of
a limit is left; the verdict is told by shape and word, with Signal for Good only.

Fixed:

- `session.rs` is untouched now and `session_tick.rs` has one line, `self.keep_checked(id);`. The
  list and its accessors live in `story.rs`; `Story::reset` keeps the list, with an assert for it
  in `session_more_tests.rs`.
- A projector that kept its old scan (the new one did not decode or could not be put in place) was
  judged by what went on during the new one. `adopt.rs` drops those checks. No test covers it yet.
- With advice on another look and found surfaces both on the sheet, two buttons were bright (so
  before this change too). The advice's button is the only one now. New test:
  `one_button_is_bright_whatever_the_verdict_with_a_surface_on_offer`; the Good test now also
  reads that *See them in Design* is bright.
- `SEEN_WELL` (50 % of the picture) says that it was chosen, not measured.

The closing check and a shift under 1 px:

- It is the pairs' rule: same `shift::estimate`, same reach, same `sure()`, same
  `SHIFT_CARRY_ON_PX`; the closing photos are already shifted back by what the scan corrected, and
  a shift that cannot be measured still counts as a moved camera. A bump of 1 px or more that is
  measured is still said.
- What it really silences is something else. The check looks at 80 by 45 cells and needs 15 % in
  2 % of them, so a true shift under 1 px hardly ever alarms (in a 1920 px picture 1 px is 4 % of
  a cell). An alarm with a measured shift near 0 is more likely a thing that moved, a camera that
  turned or zoomed about its middle, or black bars that hold the match at 0. Those now end as
  *Good* with nothing said. The pairs do the same (`verify.rs:457`). Before, the wrong reason was
  logged and nobody was told, so nothing a person saw is lost, but calling it `MovedObject`
  (*Usable*) would be more honest. To decide with a measured case.
- The new half-pixel assertion in `verify_tests.rs` most likely passes without the change, for the
  same reason: take the hunk out of `check_closing` and run it. If it stays green it proves
  nothing and needs a picture 80 to 160 px wide, or the hunk should go.

Too strict? Probably, for a pair whose shift could not be measured (`verify.rs:453`):

- It takes up to two repeats first, but once the scan's eight repeats are used, one try is enough,
  and then one pair of about twenty forces *Scan again*. "Could not be measured" is not "moved".
- The end of the scan can tell: if white and black there match the first, the camera stands where
  it stood. Marking the pair as unmeasured and letting the closing check decide would do it. Not
  changed here: it needs a real or drawn case, not a guess.
- The other way round, a nudge between the last pair and the closing photos also says *Scan
  again*, though every stripe was read from the right place. The camera does stand elsewhere then.

The existing tests that rely on a quiet closing check:

- `twenty_clean_studio_runs_raise_no_false_alarm`: compares the same photos; the change can only
  make the check quieter. Will pass.
- `a_scan_through_a_camera_that_lags_like_a_phone_still_decodes`: its closing photos show the same
  still room with other noise, averaged over the cells. Should pass; if `closing` is not `None`,
  look at late frames first.
- The 2 px and daylight closing assertions in `verify_tests.rs` do not reach the new branch's
  early return.

Other doubts:

- `verdict::judge` runs the framing check on the whole photo on the UI thread, once per result
  shown: look for a hitch with a 4K camera.
- For *Usable* with the light cut off, *Scan once more* (bright, from the advice) and *Scan again*
  (quiet) do the same thing side by side.
- `cargo xtask docs` has to run before `check-site-docs` can pass.
