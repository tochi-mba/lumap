---
id: music-mute-volume-and-songs-that-moved
title: Music: a mute that mutes the show's music, a phone volume, and songs that can be found again
status: open
priority: 2
area: music
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Nothing mutes the show's music: key M and the phone's Mute act on ambient sound only (shortcuts.rs 439, remote.html 128) and the phone has no music control. Blackout silences the music without saying so and on the ffplay fallback it does not come back (music.rs 477). A failed add or a missing ffprobe is one passing status line naming the first file only (new_show.rs 175); a moved song cannot be relinked and remove-and-re-add drops its hand-set tempo and bars (music.rs 711); .aif and .m4b are not songs (audio/mod.rs 35). Listening has no cancel and no progress inside a song (showmaker.rs 201); past two hours it is heard only to 2:00:00 without a word, and ffmpeg's reason is thrown away. Lost speakers freeze the show up to 8 s with the default sync, locked while live (av_sync.rs 23); sound over 2 s late is never corrected (jukebox.rs 898, confirm). Outside music is Windows loopback only, silent without a word elsewhere or when the PC is muted (now_playing.rs 86). Cue times are seconds with 0.1 s drags, no snap to bars and no zoom; 'Snap on the beat' is only a 0-second fade (storyboard.rs 514); 'This is one' uses the asked position, not the heard one (tempo.rs 31). Split when taken.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
