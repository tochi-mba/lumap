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
  `a_set_names_the_look_that_is_slow_and_stops_when_it_is_quick`,
  `a_quick_one_put_in_place_of_a_slow_look_is_never_named_for_it` (from the second reading)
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

## Second reading

2026-12-22, by an agent that did not write the change. By reading, and `rustfmt --check` on the
changed Rust files: nothing was compiled and no test was run.

Checked:

- Names, visibility, types, borrows and imports of every changed line, including the fields of
  `SourceSet` and `ContentMirror` that `content_thread_slow.rs` reads, the `Send` bound on a job,
  the `mod` lines, and the usual pedantic lints. `late_sources` has no user left in the code; two
  notes still name it (`todo/` and `docs/plans/todo-list-consistency-2026-12-22.md`), as history.
- No file is over 1000 lines (`content_thread.rs` is 961) and there is no new `cfg`.
- Deadlocks: a worker holds its lane's lock only to take a job and the inbox's only to hand one
  back, never both. Each job wakes one worker, and a worker looks at the queue before it waits.
- Order: the one queue already had 2 to 4 workers, so nothing could rely on jobs ending in order.
  A source is still out with one worker at a time, so it cannot overtake itself or fill a lane.
- Closing: `drop` joins only `lumap-content`, as before; `extract` waits for what is being drawn
  and only then shuts both lanes.
- `frame()` of films, cameras, Spout and shared screens takes a picture that is ready.
- The words are only in the editor's status bar and show screen, never in an output window.
- The tests go through `SourceSet` and the real UI. The film test fails with one queue: eight held
  looks take all four workers at most.

Fixed:

- `content_thread_lanes.rs`, `Lane::give`: a job given after the lane was shut stayed in the queue
  for good, and with it its film or camera, because the job and the queue hold each other. It can
  happen when a set is dropped while a tick is being given out. The old queue had it too.
- `content_thread.rs`, `Reload`, and `Slowness::keep`: content put in place of a slow look under
  the same id took over its slowness and was named for up to about 24 quick pictures. New test:
  `a_quick_one_put_in_place_of_a_slow_look_is_never_named_for_it`.
- `pace.rs` (hover) and `when-something-fails.md` said the rest of the show and the other looks
  keep moving. That is not so when as many looks are slow as there are look workers (2 to 4). Both
  now promise it for films and cameras only.

Doubts:

- `pace.rs:296`: the pictures a second come from drawing time alone. With more slow looks than
  workers each also waits its turn, so the real rate is lower than the hover says; and looks just
  under 42 ms (`content_thread_slow.rs:11`) can wait their way under 24 a second without being
  named.
- `content_thread_lanes.rs:91`: on two cores there are now four drawing threads and not two, all
  at one priority with the frame thread. Feeds are short, so it should not show; only the flight
  recorder can say.
- `content_thread.rs:864`: a look that panics still ends its worker, and its source never comes
  back. That was so before, but a lane of two feeds is emptied by two such panics.
- `content_thread_slow.rs`, `slow_look_tests.rs`: real sleeps, so a very loaded machine can fail
  them. The poll tests in `pool.rs` and `editor_ops.rs` that allow 1 ms now run beside two more
  threads: run them several times.
- An edit of a look in place (a sync, not a reload) keeps its slowness until about 24 quick
  pictures have been drawn. Left as it is: it is under a second.
- The site is stale until `cargo xtask docs` is run, and `cargo xtask ci` fails until then.

Verdict: **ready to build**. The proving lane should run all of `lumap-sources`, not only the tests
above, because every picture on the wall goes through these workers.
