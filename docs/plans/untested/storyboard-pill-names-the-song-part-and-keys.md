# A moment's pill names its start and its song part

Written, not built or run.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/storyboard.rs`: `timing_label` says "At 0:42 - Big" on
  a made show with a song; the hover gives the time to a tenth.
- `crates/lumap-app/src/editor/panels/steps/beat_strip.rs`: `part_name_at`, the part's name at a
  time of the show, from the `parts::name_at` that was there.
- `crates/lumap-app/src/editor/panels/steps/storyboard_tests.rs`,
  `crates/lumap-app/src/editor/ui_tests/song_strip_tests.rs`: the tests.
- `docs/perform/cues.md`: what the pill says. `cargo xtask docs` has to be run for the site.
- `todo/storyboard-pill-names-the-song-part-and-keys.md` rewritten to what is left, and
  `todo/practice-wall-follows-the-strip-drag.md` split from it.

## Tests written

- `a_made_moment_is_named_by_its_start_and_the_song_part_it_is_on`: two songs, a part that begins
  between two bars, and a song with no parts.
  `cargo nextest run -p lumap-app a_made_moment_is_named_by_its_start_and_the_song_part_it_is_on`
- `a_made_moments_pill_says_when_it_starts_and_the_part_of_the_song`: drops a song, makes the show
  and reads the pills and a hover text in the real UI.
  `cargo nextest run -p lumap-app a_made_moments_pill_says_when_it_starts_and_the_part_of_the_song`

## To check by hand in the app

- Perform, add a song, Make the show, Storyboard: the pills fit their cards at the narrowest width
  of the left panel, and the parts agree with the blocks on the song strip.
- Click a pill: "Until next song part" is still a choice in its menu.

## To check on the real rig

Nothing: only words on the laptop change.

## Least sure of

- That the last scene of the UI test's show is still followed by the "Dark" cue at 0:54, so its
  pill says "At 0:40 - Big". Read from `autoshow::moments`, not run.
- That a pill whose card is scrolled out of view is in the accessibility tree: the test reads all
  the pills before it scrolls.
- The accessible name keeps its lead, "Timing for <moment>: At 0:16 - Big", as every pill on the
  card has one and two moments can look alike. The to-do asked for the sentence alone.
- A moment that a person moved across two parts is named by the part half way through it.

## Left on the to-do

- Up, Down and Enter on a card, and their test: they are keys, so never written first. The to-do
  said they work; read from the code they cannot, and it now says why.
- The Practice wall following a drag: its own to-do, as it needs a preview time of its own.

## Changelog line

On a show made on a song, a moment's timing pill says when it starts and which part of the song it is on ("At 0:42 - Big"), with the time to a tenth when you point at it.

## Second reading

Read against the source; nothing was built or run. No code was changed.

Checked:

- Every name, signature, visibility and import in the diff, and the tests' helpers and struct
  literals. `rustfmt --check` on the four Rust files and `todo.py check` pass.
- In `storyboard.rs` only the import, `timing_label`, the new `clock_to_a_tenth` and the hover line
  change. Nothing is moved or reformatted, so a change to the focus of the cards there merges by
  itself unless it touches the same import line.
- The label test, worked through `Beatmap::score`, `autoshow::parts::moments`, `cue_list` and
  `start_times`: parts at 0, 16.7 and 32 land on the bars at 0, 16 and 32, the second song opens at
  60 and "Dark" is at 114. The five labels hold, and "At 1:00" once the second song has no parts.
- The UI test's show, the same way: scenes at 0, 16, 32 and 40, "Dark" at 54 (60 less the 6 s end
  fade). The last scene has a part after it, and half way (47 s) is in the second big part, so it
  says "At 0:40 - Big". The first doubt above is settled by reading.
- Cards out of view: egui makes the node of a control whether it is in view or not, and kittest
  looks through all of them. The shared `click` helper relies on the same.
- Width: the longest new words ("At 59:59 - Steady") are shorter than "Until next song part", which
  stood in the same pill, so nothing fits worse than before.
- The two claims on the to-do: egui 0.37 does say it wants the keyboard whenever anything has the
  focus, and only its own test calls `Editor::scrub_preview_at`.

Not confirmed, and what to watch, in order:

1. The UI test stands on `with_dropped`, `wait` and `click` of `song_strip_tests.rs`, whose other
   tests are said to fail on this base. It uses none of the strip, the part buttons, the tempo or
   the music's playing. If what is broken is the dropping or the listening it fails too, with an
   empty list of pills ("is not in []"); if it is the strip it does not. The cause was not found
   by reading. The label test does not use any of it and proves the words by itself.
2. The hover half of the UI test scrolls once and then points. The shared `click` scrolls twice,
   because a long panel can lay its text out again. If only "the hover text has the exact time"
   fails, scroll twice there too before looking for a fault in the app.
3. `song_strip_tests.rs` has the new test at its end: a repair that also adds there will conflict.
4. `cargo xtask docs` has to be run, or `check-site-docs` fails on `docs/perform/cues.md`. That
   page still says Up, Down and Enter work on a card; the to-do holds that.
5. For the hand check: choosing "Stay for 10 s" on a made moment changes the next pill's time and
   not its own words. "Until next song part" did not change either.

Verdict: ready for the lane, with doubts (the UI test's shared fixture may be broken on this base)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
