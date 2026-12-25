---
id: music-mute-volume-and-songs-that-moved
title: Music: a mute that mutes the show's music, a phone volume, and songs that can be found again
status: open
priority: 2
area: music
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-control/assets/remote.html, crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/new_show.rs, crates/lumap-sources/src/audio/mod.rs, crates/lumap-sources/src/showmaker.rs, crates/lumap-session/src/state/av_sync.rs, crates/lumap-sources/src/jukebox.rs, crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-app/src/editor/panels/steps/storyboard.rs, crates/lumap-app/src/editor/panels/steps/beat_strip/tempo.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Nothing mutes the show's music: key M and the phone's Mute act on ambient sound only (shortcuts.rs 439, remote.html 128) and the phone has no music control. Blackout silences the music without saying so and on the ffplay fallback it does not come back (music.rs 477). A failed add or a missing ffprobe is one passing status line naming the first file only (new_show.rs 175); a moved song cannot be relinked and remove-and-re-add drops its hand-set tempo and bars (music.rs 711); .aif and .m4b are not songs (audio/mod.rs 35). Listening has no cancel and no progress inside a song (showmaker.rs 201); past two hours it is heard only to 2:00:00 without a word, and ffmpeg's reason is thrown away. Lost speakers freeze the show up to 8 s with the default sync, locked while live (av_sync.rs 23); sound over 2 s late is never corrected (jukebox.rs 898, confirm). Outside music is Windows loopback only, silent without a word elsewhere or when the PC is muted (now_playing.rs 86). Cue times are seconds with 0.1 s drags, no snap to bars and no zoom; 'Snap on the beat' is only a 0-second fade (storyboard.rs 514); 'This is one' uses the asked position, not the heard one (tempo.rs 31). Split when taken.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

Where it lives, found by grep on 2026-12-22 (the line numbers above have moved; the files are
now in the front matter): key M is read in `crates/lumap-app/src/editor/shortcuts.rs`
(`mute: i.consume_key(Modifiers::NONE, Key::M)`, which the live-keys test names
`AmbientSound`); the phone's "Mute" chip is `ambient-sound` in
`crates/lumap-control/assets/remote.html`; blackout mutes the music in
`crates/lumap-session/src/state/music.rs` (`set_muted`); songs are added in
`crates/lumap-session/src/state/new_show.rs`; the kinds of song file are a list in
`crates/lumap-sources/src/audio/mod.rs` (it has "aiff" and not "aif" or "m4b"); listening is
`crates/lumap-sources/src/showmaker.rs`; lost speakers and sync are
`crates/lumap-session/src/state/av_sync.rs` and `crates/lumap-sources/src/jukebox.rs`; outside
music is `crates/lumap-sources/src/live_input/now_playing.rs`; cue times and "Snap on the
beat" are `crates/lumap-app/src/editor/panels/steps/storyboard.rs`; "This is one" is
`crates/lumap-app/src/editor/panels/steps/beat_strip/tempo.rs`.

Everything above is "read from the code, not run". For each part, first write the test that
shows the fault.

UI/UX, part by part.
- Mute: one word for one thing. "Mute" (key M, and on the phone) mutes everything lumap
  plays, music included; the hover says so. Live, M is not saved into the show (decided, D3; the key
  table is keys-that-act-in-a-live-show). If ambient sound alone must be mutable, that is
  "Mute room sound", somewhere else. The phone gets a music volume slider beside it for the
  Full and Show roles.
- Blackout and music (decided, D3): Blackout darkens the wall and leaves the music playing;
  Stop the show is what silences it. So blackout stops calling `set_muted`, and the `ffplay`
  fallback has nothing to bring back. Blackout itself must never wait for the sound.
- Adding songs: each file that failed is listed with its reason and a next step ("song.m4b:
  lumap cannot read this kind of file"; "ffprobe is missing: install ffmpeg, or reinstall
  lumap"), in a list that stays until closed, not one passing line about the first file.
- A song that moved: its row says "File not found" with "Find it...". Pointing at the file
  keeps its hand-set tempo and bars.
- Listening: a bar per song with "Cancel". Past two hours it says what it did ("Listened to
  the first 2 hours of this song"). When ffmpeg fails, its reason is shown in plain words
  with the raw line under "Details".
- Lost speakers: the show does not freeze for 8 s; say what lumap does and let the person
  choose even while live ("Carry on without sound" / "Wait for the speakers").
- Outside music where it cannot be heard (not Windows, or the PC muted): the card says so
  ("lumap can only hear this computer's sound on Windows" / "The computer is muted").
- Cue times: snap to bars while dragging (hold Alt for free), a zoom, and "Snap on the beat"
  either does what it says or is renamed to what it does ("No fade").
- Every new control has a spoken name; errors are text with a next step, not a colour.
- During a show: mute, volume and blackout work; adding, finding and listening do not, and
  say why.
- Words to update: `docs/perform/music.md`, `docs/interactive/phone-remote.md`,
  `docs/reference/shortcuts.md` (made by `cargo xtask reference`),
  `docs/reference/troubleshooting.md`, `CHANGELOG.md`.

Done looks like, for each part: the fault's test, then a test through the real way in: the
key and the phone's route for mute (`crates/lumap-app/src/editor/ui_tests/show_tests/` and
`tests/remote/`), the Add songs path for the failures, the UI for "Find it...", a `FakeOut`
that loses its sound for the speakers.

Split when taken (the to-do says to). In this order:
1. Mute means the music too, on the key and the phone; blackout leaves the music playing and
   Stop the show silences it.
2. Phone music volume.
3. Failed adds listed with reasons; .aif and .m4b; a moved song found again with its tempo
   kept.
4. Listening: cancel, progress, the two-hour limit said, ffmpeg's reason kept.
5. Lost speakers and late sound.
6. Outside music says when it cannot hear.
7. Cue times: snap to bars, zoom, the name of "Snap on the beat", "This is one".

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D3 decided: Blackout darkens the wall and leaves the music playing; Stop the show silences it (this to-do owns that sentence; the-live-hand cites it). The UI bullet and split item 1 said blackout goes on silencing the music; changed. M mutes all sound live and is not saved (keys-that-act-in-a-live-show).

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: lost sound is told three ways: the-live-hand ('cues keep time on the clock, lights carry on'), music-mute-volume-and-songs-that-moved (lost speakers freeze the show up to 8 s, locked while live) and show-av-sync-osc-address ('decide whether it is meant to be changed live'). the-live-hand's sentence is the wanted behaviour.
