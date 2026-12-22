# resume-cue-without-music: written, not built or run

**Put last night's show back on the wall** runs last night's cue as before, then stops the music
in the same call, before the tick that would ask the player for a song. Nothing saved changes, and
the cue, its fade and its follow-on run as they did.

## Files changed

- `crates/lumap-session/src/resume.rs`: `resume_last_night` stops the jukebox after `cue_go`, and
  adds `CUE_WITHOUT_MUSIC` to the status line (so to the note beside the wall line) when that cue
  had started music. One test.
- `docs/ambient/after-a-restart.md`, `docs/reference/troubleshooting.md`: a sentence each. The
  site pages are not regenerated.
- `CHANGELOG.md`: one line under Fixed.

## Tests written

- `last_nights_cue_comes_back_without_its_song_until_go`: a show and a last-night file on disk are
  read back, three frames ask the fake player for nothing, the look is on, the cue is selected; GO
  then asks for the song at the next cue's place, and GO on the first cue from its beginning.
  Without the change the first frame asks for the song.

`cargo nextest run -p lumap-session --all-features -E 'test(/resume::|resume_note::|last_night/)'`

`cargo nextest run -p lumap-app --all-features -E 'test(/last_night/)'` (the older ones: their shows
have no songs, so their lines should be unchanged)

## To check by hand in the app

- A show with a song, on its first cue, ambient scene off: close, open, press the button. The look
  is there, nothing sounds, the line says so. GO on the first cue: the song from its beginning.

## To check on the real rig

- The same, with the projector and speakers: the wall looks as it did before this change.

## Least sure of

- Nothing was compiled.
- A look or effect driven by the music has no music to follow until GO, so it rests. That follows
  from the silence, but it is a difference on the wall for such looks.
- A rule that runs on a cue's GO still runs on a resume, as before. Its own sounds, if a rule can
  make any, were not traced.

## Left on the to-do

See the note there: a list that loops starts its song by itself when it comes round, and the
restart after a crash (`Resumed::go_live`) still starts the song.

## Second reading

Read against the source at 5e42214 and 7c7bd69a. Nothing was compiled or run.

**Verdict: send back: must be built and second-reviewed.** Nothing saved changes, but what the
wall shows can change by more than music-driven looks (first point below).

What stands in the way:

- **The wall.** `Editor::show_running` is true while the list follows on or the music plays. For a
  cue that waits for GO, the music was the only thing keeping it true, so with the music stopped a
  resumed cue no longer counts as a show once its fade is over. While editing (which a resume always
  is) `a_show_plays` (`state/ambient_night.rs`) is then false, and `night_layer` lays the night over
  the show's picture: Evening wind-down dims and warms it, Sleep can darken it, a Path Light can
  show. Before, that waited until the song was over. It needs one of those to be on (all are off by
  default). Memory pins with "hide during show" also show again (`tick_memory_pins`), and the edge
  glow is free to come up (`edge_glow_rule`). "The wall looks as it did before this change", under
  "To check on the real rig" above, is therefore not true for such a room.
- **A list that loops** still starts its song with nobody pressing GO, when it comes round to the
  first cue (`tick_cues`). The writer says so on the to-do; the task's aim is not met for such a list.
- A candidate for both, for whoever builds it, not tried: hold the music (`jukebox.pause(clock)`)
  in place of `stop()`. `playing()` stays true, `seek` keeps the hold when the list comes round, and
  `cue_go` already lets held music go. But `show_paused()` is then true, so the transport would offer
  Resume, and the audio and video lock stands idle while the list runs. Both need a look.

What was checked and holds:

- `stop()` clears `origin`; `tick` returns at once without one, so later frames ask for nothing.
  Only `start_music` or a person's own play or scrub sets it again. A running cue clock does not,
  until the list comes round.
- A stopped jukebox cannot hold the cues: `tick` gives no wait, `is_buffering` is false and
  `authoritative_position` is `None`, which the lock takes as no music. `stop()` also clears what a
  change of the sound delay still owed.
- A later GO is as before: `start_music` finds nothing to `seek` and calls `play`, which stops and
  starts afresh, and `begin_preroll` resets the lock. GO on the next cue of a list that runs itself
  asks for the song at 5 s in the test, GO on the first cue at 0 s; both follow from the code.
- The line on the screen is true for a list that runs itself, one that does not, and one cue. It is
  shown only when the cue had started music. It is not the whole story: in a list that runs itself
  the next GO starts the music too, at that cue's place. With one cue the GO button has no next cue,
  so the cue itself has to be clicked. Its words are plain, and GO and cue are in `docs/terms.json`.
- A rule on "Music changes" no longer runs on a resume, as no music plays; a rule on a cue's GO does.

Per test: `last_nights_cue_comes_back_without_its_song_until_go` goes through the file on disk and
`resume_last_night`. Without `stop()` the first `tick_cues` starts the song, so
`out.started().is_empty()` fails. It does not cover a list that waits for GO, a list that loops, or
the night.

Fixed here (words only):

- `docs/reference/troubleshooting.md`: "Nothing plays out loud until somebody presses GO" was false
  (a list that loops, ambient sound). It now says only that the song does not start with the cue.
- `CHANGELOG.md`: the same claim, "the music waits for GO", is gone.

Also for the lane: `last_night_comes_back_on_the_projector_or_waits_for_it` in
`displays/settle_tests.rs` calls `resume_last_night` too, and `cargo xtask docs` must be run, or
`check-site-docs` fails on the two changed guides.
