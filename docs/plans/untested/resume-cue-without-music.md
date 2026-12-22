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
