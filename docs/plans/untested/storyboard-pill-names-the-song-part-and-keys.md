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
