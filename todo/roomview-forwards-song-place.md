---
id: roomview-forwards-song-place
title: A look shown through a room view keeps the song's beat
status: open
priority: 3
area: library
files: [crates/lumap-session/src/room_view.rs]
depends: []
added: 2026-12-20
---
RoomView passes the music pulse and the hour on to the source it wraps, but not set_song_place or set_audio_bands, so a look with beats_per_cycle shown through a room view runs at its own speed. Done when a test gives a wrapped look a song place and sees its phase follow the beats.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

`crates/lumap-session/src/room_view.rs`: the wrapper forwards `set_playback`, `set_audio_pulse` and `set_hour` to the source inside (about lines 126 to 133). `set_song_place` and `set_audio_bands` are not there (grep finds neither name in the file). There is also `crates/lumap-vision/src/room_view.rs`, the pure half; the change is in the session one.

## Done looks like

- The two calls are forwarded. The test builds a room view round a look with `beats_per_cycle`, gives it a song place through the room view (not by reaching inside), and finds its phase where the beats say; a second test gives bands and finds the look reacts. Both fail on today's code.
- Check the other wrappers for the same hole while there (anything that holds an `inner` source), and say which were looked at.

## UI/UX

No new control. A person sees a look that pulses on the beat keep doing so when it is shown across the whole room through a room view, where today it drifts off the music. Guide: none unless `docs/design/whole-room.md` says looks lose the beat. CHANGELOG under Fixed.

## Docs & ADRs to update

- docs/design/library.md and docs/design/looks.md where a person would notice; CHANGELOG.md.
