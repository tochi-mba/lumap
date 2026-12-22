---
id: lost-sound-is-said-for-every-mixer
title: Lost sound is said on the status line for game sounds, voice and room audio too
status: open
priority: 3
area: audio
files: [crates/lumap-sources/src/audio/sink_watch.rs]
depends: []
added: 2026-12-21
---
Left from silent-ffplay-is-lost-sound (2026-12-21). The music and ambient mixers say on the status line when the sound stopped reaching the speakers; the other mixers (game sounds, the companion's voice, room audio, the speakers card) only log it. Also a sink that will not open at all is still silent. Say both the same way. listen.rs is at 999 lines and mixer.rs at 995.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. The sentence is `SOUND_LOST` in `crates/lumap-sources/src/audio/sink_watch.rs`
("The sound stopped reaching the speakers, so lumap started it again. ..."); the mixer hands
it over once through `take_trouble` (`crates/lumap-sources/src/audio/mixer.rs`,
`mixer_aside.rs`, the `AudioOut` trait in `player.rs`). The music and ambient mixers' owners
ask for it and put it on the status line; find those two callers (grep `take_trouble`) and do
the same where the game sounds, the companion's voice, room audio and the speakers card own
their mixers. `mixer.rs` is 995 lines and `listen.rs` 999: any new code goes in a new file.
`silent-ffplay-is-lost-sound`, which this is left from, is no longer on the list.

UI/UX.
- Where: the status line at the bottom of the window, the same place and the same sentence
  as for music, with what lost it in front: "Game sounds: ...", "The companion's voice: ...",
  "Room audio: ...".
- A sink that will not open at all is silent today. Say it the same way, with a next step:
  "lumap cannot reach the speakers. Check that they are on and chosen in Windows' sound
  settings." and say once when it works again.
- Say each loss once, not on every retry, and never on the projector.
- During a show the sentence stays on the laptop's status line; nothing stops and blackout is
  untouched.
- The status line is text, so a screen reader reads it; no colour-only mark.
- Phone remote: if the phone already shows the music's lost-sound line, show these too;
  otherwise nothing new.
- Words to update: `docs/reference/troubleshooting.md`, "No sound"; `CHANGELOG.md`.

Done looks like: for each mixer, a test with `FakeOut` told to lose its sound
(`tell_trouble`, as `crates/lumap-sources/src/jukebox/tests.rs` does for music) finds the
sentence on the editor's status once; a test with a sink that never opens finds the "cannot
reach the speakers" sentence; a UI test reads it from the status bar.

## Docs & ADRs to update

docs/reference/troubleshooting.md, No sound.
