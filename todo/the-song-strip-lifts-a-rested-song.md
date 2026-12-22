---
id: the-song-strip-lifts-a-rested-song
title: After a muted show, playing from the song strip is heard, and a party's list that comes round has its music
status: open
priority: 2
area: live
files: [crates/lumap-session/src/state/beat.rs, crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/new_show/party.rs, crates/lumap-session/src/state/music_transport_tests.rs, crates/lumap-session/src/state/beat_tests.rs]
depends: []
added: 2026-12-22
---
Found by the last reading of `keys-that-act-in-a-live-show`, from the code, not run.

**What a person sees today.** They mute a live show with `M` and leave the show while its cues still run. The song stops, as decided. Then they click a place on the song strip to hear it: the cues move there and there is no sound, and nothing says why. GO, *Resume show* and *Play music* do bring the music back. Also: where a party's first songs (or the strip, with stopped cues) started the music by themselves, a list that comes round to its first cue plays on in silence.

**What they should see.** Playing from the strip is somebody playing something, so the song is heard from that place. Once music is playing again, by whatever a person pressed, a list that comes round brings its music with it. Nothing else changes: a list that comes round by itself after a muted show, with nobody having played anything, stays silent, and so does a scrub of the transport.

**Where.** `end_show_mute` in `music.rs` sets `music_rests`; only a GO, *Resume show* and `toggle_music` clear it. `play_music_from` and `play_show_from` in `beat.rs` (about lines 114 to 140) go to `seek_show`, which starts no music while `music_rests` is set, or call `jukebox.play` and leave it set. Clear it in those two before they seek or play, not in `seek_show`, which a scrub uses too. Then look at how `new_show/party.rs` starts a party's first songs.

**The test that proves it**, in `music_transport_tests.rs` beside the tests of a muted show's end: a show with songs and running cues, `toggle_show_mute`, `exit_show_mode`, then `play_show_from(12.0, now)`: the jukebox plays and its `FakeOut` was asked to start the song near 12 s. A second one lets the list come round after that and finds the music playing; a third seeks with `seek_show` alone and finds it silent.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
