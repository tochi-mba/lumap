# slow-looks-are-said-and-eased

Written 2026-12-22, not built or run. Only `rustfmt` has read the Rust.

A look that draws fewer than 24 pictures a second for about a second is named in the status bar
and on the show screen. Films, cameras, Spout and shared screens are drawn by workers of their
own, so slow looks no longer hold them up.

## Files changed

- `crates/lumap-sources/src/content_thread_lanes.rs` (new): the two lanes of workers, moved out of
  `content_thread.rs`. Looks keep the 2 to 4 they had; feeds have 2 more.
- `crates/lumap-sources/src/content_thread_slow.rs` (new): which content is slow, and
  `SourceSet::slow_looks()`.
- `crates/lumap-sources/src/content_thread.rs`, `source_set.rs`: use both; `late_sources()` removed.
- `crates/lumap-session/src/pace.rs`: `slow_here()`, and `Pace::said` names a slow look where it said
  *Smooth*.
- `crates/lumap-app/src/editor/panels/status_bar.rs`, `show_mode.rs`: the words, and why on hover.
- `crates/lumap-app/src/editor/ui_tests/slow_look_tests.rs` (new) and `mod.rs`.
- `CHANGELOG.md`, `docs/perform/when-something-fails.md`, `docs/developers/logs.md`,
  `docs/developers/lab.md`. Site docs not regenerated: run `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-sources --all-features -E 'test(/content_thread::/)'`:
  `a_film_keeps_playing_while_slow_looks_hold_every_look_worker`,
  `one_long_picture_is_not_a_slow_look_and_a_second_of_them_is`,
  `a_widget_that_redraws_once_a_second_is_not_slow`,
  `a_set_names_the_look_that_is_slow_and_stops_when_it_is_quick`
- `cargo nextest run -p lumap-session --all-features -E 'test(/slow_looks_are_named/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/slow_look_tests/)'`:
  `a_slow_look_is_named_in_the_editor_and_live_until_it_is_quick_again`
- Tests that were there and cover the moved code:
  `cargo nextest run -p lumap-sources --all-features -E 'test(/content_thread|mend/)'`,
  `cargo nextest run -p lumap-session --all-features -E 'test(/pace|editor_ops/)'`

## To check by hand in the app

- Put a heavy look and a film on two surfaces. The status bar names the look, the hover gives its
  pictures a second, and the film does not stutter.
- Go live: the show screen names it in place of *Smooth*. Swap the look: the words go.
- The words fit in the status bar in a narrow window.

## To check on the real rig

- Flight recorder before and after, with two heavy looks, a film and a camera at once. No number
  has been measured.

## Least sure of

- That it compiles: names, visibility and lifetimes were checked by reading only.
- That 24 pictures a second for a second is the right line. A look near 42 ms a picture could be
  named and unnamed in turn; the memory in `Slowness` is meant to stop that.
- That two more threads do not slow the looks on a computer with two cores.
- Which kinds are feeds was read from their `frame()`. Image sequences stay with the looks: they
  are read on a thread, but it was not checked how costly each picture is after that.
- The app and set tests use real time (a 120 ms look) with 20 seconds to get there.

## Left on the to-do

The *Lighter* step-down (it changes the projector's picture), the pace for a 120 Hz projector
(`editor/frame.rs` belongs to another crew), and the measurements.
