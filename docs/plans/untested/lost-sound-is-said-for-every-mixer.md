# lost-sound-is-said-for-every-mixer: written, not built or run

The room audio and the companion's voice now say lost sound on the status line, by name, and a
sound output that will not open is said by every mixer somebody asks. **Game sounds stop at the
lower layer**: the player can say it, and the app does not ask yet (`lumap-app` was held).

## Files changed

- `crates/lumap-sources/src/audio/sink_watch.rs`, `sink.rs`: the sentence `NO_SPEAKERS`.
- `crates/lumap-sources/src/audio/sink_pump.rs`: a sink that will not open is said, once until the
  sound has played well for 10 s, through the same `tell_sound_lost` as a lost one.
- `crates/lumap-sources/src/audio/mixer_aside.rs`: a doc comment.
- `crates/lumap-sources/src/voice.rs`, `crates/lumap-session/src/state/companion_runtime.rs`:
  `VoicePlayer::take_trouble`, asked every frame in `tick_companion`.
- `crates/lumap-session/src/state/room_loops.rs`: the room's mixer is asked every frame, from
  `keep_wall_loops_in_step` (called by `tick_ambient`).
- `crates/lumap-sources/src/game_sfx.rs` (one `mod` line), `game_sfx/trouble.rs` (new):
  `GameSfxPlayer::take_trouble`. No caller yet.
- Tests: `audio/mixer_tests.rs`, `room_loops_tests.rs`, `companion_tell_tests.rs`.
- `docs/reference/troubleshooting.md`, `CHANGELOG.md`, the to-do.

## Tests written

- `speakers_that_will_not_open_are_said_once_and_the_sound_comes_when_they_do`:
  `cargo nextest run -p lumap-sources --all-features -E 'test(/speakers_that_will_not_open/)'`
- `lost_game_sounds_are_said_once_and_by_name`:
  `cargo nextest run -p lumap-sources --all-features -E 'test(/lost_game_sounds/)'`
- `room_sound_that_no_longer_reaches_the_speakers_is_said_once`:
  `cargo nextest run -p lumap-session --all-features -E 'test(/room_sound_that_no_longer/)'`
- `a_voice_that_no_longer_reaches_the_speakers_is_said_once_and_a_bad_line_is_not`:
  `cargo nextest run -p lumap-session --all-features -E 'test(/a_voice_that_no_longer/)'`

The neighbours too: `-p lumap-sources -E 'test(/mixer|sink|voice|game_sfx/)'` and
`-p lumap-session -E 'test(/room_loops|loops_tests|companion/)'`.

## To check by hand in the app

- With a wall sound loop playing, end lumap's `ffplay` process: the status line says
  "Room audio: The sound stopped reaching the speakers...", once, and the loop comes back.
- The same while the companion speaks: "The companion's voice: ...".

## To check on the real rig

- Unplug or switch off the speakers with music, room audio and the voice all going. Each mixer has
  its own loss, so the line may change from one to the next; the last one stays.
- Which sentence Windows gives with no sound output at all: `ffplay` may start and then end, which
  is "The sound stopped reaching the speakers", not "cannot reach the speakers".

## Least sure of

- `NO_SPEAKERS` is said when `ffplay` cannot be started or takes no header. See the line above:
  a missing sound device may more often come out as the other sentence.
- The room test lets a decoder say the sentence, since a headless mixer has no sink to lose. It
  proves the way from the room's mixer to the editor; `mixer_tests.rs` proves the way into the mixer.
- `tick_companion` and `tick_ambient` are taken to run every frame, also during a show. Read from
  their comments and one caller each, not followed to the end.
- A compiler may disagree about: `RefCell::new(None)` inferred from its one assignment, and the
  `Ok(Box::new(Hears(..)))` closure being coerced to `Box<dyn OutSink>` (both in `mixer_tests.rs`).
- The voice's decoder errors are left out on purpose (they read "not a RIFF/WAVE file"); they stay
  in the log, as before.

## Left on the to-do

Game sounds' one call in the app, the speakers card and the aiming tick, saying when the sound is
back, and a UI test on the status bar. The exact lines are in the to-do.

## Second reading

Read against the source at 61402a0; nothing compiled or run.

Checked: every new name, import, signature and visibility; the closures' types; locks (the mixer's
is never held while a sink opens, and the room's store then the mixer's is the order used
elsewhere); lints of `Cargo.toml`; files under 1000 lines; no new platform `cfg`, no dependency.
`GameSfxPlayer::take_trouble` is `pub` on a `pub` type in a `pub` module: no dead-code warning, but
no caller either. Nothing else is left dead.

Fixed:

- `audio/mixer_tests.rs`, `speakers_that_will_not_open...`: both doubted types are written out. As
  read they compiled before as well.
- `audio/sink_pump.rs`: the failed opening is now said in one block of `pump_with`, around `open`.
  `Feeding::open`, `Feeding::lose` and `feed_until_stopped` are as they were at the base, and the
  helper `tell` is gone. This replaces the description of `sink_pump.rs` above only in where it is.
- `docs/reference/troubleshooting.md`, "No sound", 5: it said what the speakers do; the code says
  this only when `ffplay` will not start or takes no header.
- `CHANGELOG.md`: names which sounds say it, so game sounds are not claimed.

Said once: each mixer has its own `Watch`, and `first_loss` is true once until a sink has played
for 10 s; `take_trouble` empties the slot, so no frame says it again. Room audio and the voice go
straight to `Editor::problem`, music through `Jukebox::trouble`; the ambient scene goes to
`Editor::status` only. Four mixers losing one device say four sentences, one each; `problem` holds
one, so the last stays. A mixer that only plays sounds under 10 s never counts as healed, so its
second loss is not said (as before this change).

Per test, does it fail without the change:

- `speakers_that_will_not_open...`: yes, the first `until` runs out. Drives the real pump with a
  stand-in sink, not `ffplay`.
- `lost_game_sounds...`: yes (no such method). Proves the player only, not the app.
- `room_sound_that_no_longer...`: yes, `problem` stays `None`. It proves that `tick_ambient` asks
  the room's mixer and says the answer once with its name. It does not prove that a lost sink
  reaches it: the decoder says the sentence. `a_sink_that_stops_reading...` proves that half.
- `a_voice_that_no_longer...`: yes. Drives `tick_companion` with `FakeOut`, not a real mixer.

Not decided by reading:

- `site/docs/reference/troubleshooting.html` and `site/docs/search.json` are stale until
  `cargo xtask docs` is run; `check-site-docs` fails before that.
- Tests that reach a real `MixedAudioOut::open_system` on a machine with `ffplay` and no sound
  device can now get "Room audio: ..." in `status` and `problem` some time after a sound. Not seen;
  look here first if a test about the status line becomes unsteady.

Verdict: ready for the lane, with `cargo xtask docs` run and its files committed there.
