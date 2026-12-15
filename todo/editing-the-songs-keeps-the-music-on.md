---
id: editing-the-songs-keeps-the-music-on
title: Changing the list of songs while a show plays no longer leaves the show silent
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-sources/src/jukebox.rs]
depends: []
added: 2026-12-15
---
What is wrong: in edit mode a show may play while its songs are edited. edit_soundtrack in music.rs stops the jukebox before any change to the list (a song moved, removed, its gain or the crossfade), and a stopped jukebox has no start time, so it never begins again: the cues run on and the room is silent until the next GO. Read from the code on 2026-12-15, not run.

What is wanted: a change that leaves the song now heard where it is (a later song moved or removed, its own gain) keeps it playing. A change that moves it goes on from the same place in the show, as a seek does, and the status bar says so.

Done when: tests with FakeOut show that moving a later song while the first one plays leaves the first one sounding, and that removing the first starts the right song at the right second; with no show playing nothing starts to sound.
