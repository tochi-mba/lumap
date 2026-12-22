# sound-delay-that-measures-itself: written, not built or run

The sums under the setting, the setting, and the maths that finds a delay in a recording. **The
app does not reach any of it yet**: nothing sets the delay, so shows play exactly as before.

## Files changed

- `crates/lumap-sources/src/audio/delay.rs` (new; one `pub mod` line in `audio/mod.rs`): the test
  sound (five rising chirps at uneven gaps), `measure` (finds the delay in a recording, or says why
  not) and `light_waits` (speaker's delay less the projector's).
- `crates/lumap-sources/src/audio/delay_tests.rs` (new).
- `crates/lumap-sources/src/jukebox.rs`: `set_delay` and `delay`. Every place the jukebox tells is
  the played place less the delay; the next song is asked for that much earlier; a change while a
  song plays is taken up at the next tick.
- `crates/lumap-sources/src/jukebox/tests.rs`, `crates/lumap-sources/src/recorder/sound.rs` (a test
  and a line of comment: the recorder needed no change).
- `crates/lumap-session/src/settings.rs`: two fields with serde defaults, `sound_delays_ms` (by
  output name, the empty name being the default output) and `projector_delay_ms`; and
  `settings_tests.rs`.

`sink.rs`, `mixer.rs` and `player.rs` needed no change: the jukebox is the one place.

## Tests written

`cargo nextest run -p lumap-sources --all-features -E 'test(/audio::delay::/)'`

- `a_speakers_delay_is_found_in_noise_within_five_thousandths` (0, 34, 190 and 400 ms)
- `a_louder_echo_does_not_pass_for_the_sound_itself`
- `a_room_too_loud_or_a_speaker_that_is_off_gets_no_answer`
- `three_chirps_are_enough_and_two_are_not`
- `hum_other_rates_and_a_recording_begun_early_make_no_difference`
- `a_recording_that_cannot_hold_the_answer_is_refused`
- `the_light_waits_for_the_speaker_less_what_the_projector_takes`

`cargo nextest run -p lumap-sources --all-features -E 'test(/jukebox::/)'` (the older ones too)

- `a_late_speaker_makes_the_cues_wait_and_the_next_song_is_asked_for_that_much_earlier`
- `every_place_told_is_what_the_room_hears`
- `a_projector_slower_than_the_sound_makes_the_cues_run_ahead`
- `a_delay_changed_while_a_song_plays_is_taken_up_whole_and_once`

`cargo nextest run -p lumap-sources --all-features -E 'test(the_film_has_the_sound_when_the_room_heard_it)'`

`cargo nextest run -p lumap-session --all-features -E 'test(the_sound_delays_are_kept_by_output_and_an_old_file_has_none)'`

Then the music and sync tests of lumap-session, which use the jukebox with no delay:
`cargo nextest run -p lumap-session --all-features -E 'test(/music|av_sync|waking|beat/)'`

The Rust has not run. The same sums in a throwaway numpy model gave, for the recordings of the
tests, errors of 0.4 ms at most and the refusals the tests expect; for 200 delays drawn from 0 to
500 ms in noise nearly as loud as the chirps, at most 0.43 ms off, none refused; and for 200
recordings of noise alone, no answer. That speaks for the method and its limits, not for the Rust.

## To check by hand in the app

Nothing shows yet. A show with music starts, scrubs, crossfades and holds as before.

## To check on the real rig

After the screen is built: how far off the answer is with a real speaker and microphone (the
microphone's own delay is in it, perhaps 10 to 30 ms), and whether `MATCH` (0.3) suits a real room.
It was worked out for white noise.

## Least sure of

- That each camera's measured lag holds the projector's delay (it is timed from a picture being
  sent to the camera seeing it). The recorder's sums rest on it; read from the names and comments
  in `scan/store.rs`, not followed to the end.
- The older jukebox tests that compare exact numbers: with no delay the sums should give the same
  bits, except the learned lead, which now has a rounding-size term taken off.
- `sync_origin_to` (the audio and video lock) with a delay: it is given
  `authoritative_position`, which has the delay taken off, so the two should agree. No test has
  both.
- An echo more than 1.7 times as strong as the sound itself would be taken for it.
- A compiler may disagree about: the inferred `f32` of the `vec![0.0; ...]` buffers in
  `delay_tests.rs`, and clippy's pedantic lints in `delay.rs`.

## Left on the to-do

1. The wiring, one line before `self.jukebox.tick` in `tick_cues`
   (`crates/lumap-session/src/state/music.rs`, another crew's file): `self.jukebox.set_delay(...)`
   with `light_waits(&settings.sound_delays_ms, output, settings.projector_delay_ms)`. The editor
   does not hold the settings, so the app hands the number over in `apply_settings`
   (`crates/lumap-app/src/editor/mod.rs`) and when the output changes. Then a session test that cue
   times and look beats move by 0.2 s.
2. The screen: *Match the light to the speaker*, by ear (microphone, asked first) and by eye (*Light
   first*, *Sound first*), the number to type, *Start again*; the Speakers card. Playing
   `test_signal` and recording it need a real speaker and microphone.
3. *Play songs through*: `MixedAudioOut` still has no `output_devices` or `on_device`.
4. The level and band meters (`levels`, `bands`) are not held back: looks driven by loudness, and
   by outside sound, still run ahead of a late speaker.
5. The guide, `docs/terms.json` and the CHANGELOG line, once a person can reach it.

## Second reading

Read, not built or run: no cargo command was used. By a reader who did not write it.

**Checked as a compiler.** Every name, import, signature and literal in the diff against the source at
HEAD; the inferred `f32` of the buffers in `delay_tests.rs` (each is fixed by the `&[f32]` or
`Vec<f32>` it is given to); casts (the lossy-cast lints are allowed in this workspace); slice bounds in
`measure`; `Copy` and `PartialEq` where tests need them; `mod` and `#[path]` lines; rustdoc links;
`rustfmt --check`; no file over 1000 lines (`jukebox.rs` 983, `settings.rs` 987: little room left).

**No delay set: the same numbers, to the bit.** `lead + 0.0` and `x - 0.0` change nothing. `asked`
gives `place.max(0.0)` as before, and `due` is `place - place + 0.0`, exactly 0, for every song that is
not early; only those teach the lead, so the learned lead is exact too (the doubt above is settled).
`owed` stays 0, so no wait is added, and `longest` is `LONGEST_LEAD`.

**Settings.** The struct has `#[serde(default)]`, both fields too, so an old file loads. A plain value
after a table is fine with toml 0.9 and there already (`utc_offset` after `film_cameras`). All fourteen
literals of this type in the workspace end in `..Settings::default()`.

**The audio and video lock: a delay did break it.** `authoritative_position` told the beginning (its
`.max(0.0)`) while the first of the music was still on its way to the room. The lock then set the
timeline's zero there with `sync_origin_to`, too early by up to the delay; the next tick found the
sound behind and told the cues to wait a second time. With a player of 0.1 s and a speaker of 0.2 s
the cues would have run 0.2 s late for the whole show. After that first moment the lock and the
jukebox agree: both take the delay off.

**Fixed.**

- `jukebox.rs`, `authoritative_position`: no place until the room hears the music (only with a delay
  above 0, so nothing changes without one).
- `jukebox.rs`, `song_place`: at a song change the song coming in plays before the room hears it, and
  `heard_place` and `song_place` said `None` for that long, so beat looks lost the beat at every song.
  They now go by the song still heard.
- `delay.rs`: `FIRST` says where its number comes from.
- The to-do's text now says only what is left.

**Tests added.** `the_song_coming_in_is_not_the_one_heard_until_the_room_hears_it` in
`jukebox/tests.rs` (fails without either fix: `Some(0.0)` for `None`, and an `unwrap` of `None`), and
`a_late_speaker_holds_the_cues_back_once_with_the_audio_and_video_locked` in
`crates/lumap-session/src/state/music_transport_tests.rs`, through `cue_go` and `tick_cues` (without
the fix the second cue goes at 105.5, not 105.3). Written, not run:
`cargo nextest run -p lumap-session --all-features -E 'test(/music_transport/)'`

**Does each of the writer's tests fail without the change?**

- The six recording tests of `delay.rs`: yes, they check answers against delays put in by hand. The
  same sums done again in a second throwaway numpy model, with the tests' own noise and numbers, gave
  0.42 ms off at most and every refusal. That is the method, not the Rust.
- `the_light_waits_...`: yes, literal numbers.
- `a_late_speaker_makes_the_cues_wait_...`: yes for 34, 190 and 400 ms; its 0 case passes on the old
  sums, as it should.
- `every_place_told_...`, `a_projector_slower_...`, `a_delay_changed_...`: yes, each number moves by
  the delay.
- `the_film_has_the_sound_when_the_room_heard_it`: yes, without the delay the song sits at 3.85 s or
  3.9 s, not 4.05 s.
- `the_sound_delays_are_kept_...`: yes, through a file on disk.

**Could not decide by reading.**

- A pause between the player starting and a late speaker being heard holds the music at 0, not a
  little before it, so the cues may then wait up to the delay too long. Rare; on the to-do, item 1.
- `MATCH`, `FIRST` and the echo limit in a real room.
- That the default lag, of a camera never measured, holds the projector's delay. A lag measured by the
  flash does: it is timed from the picture being sent.

**Files.** The writer stayed within the sheet's list. This reading also touched
`music_transport_tests.rs` (one test at its end).

**Verdict: ready for the lane.** The app still does not set a delay.
