---
id: wall-loops-follow-show-mode
title: Wall loops take their show-mode level when the show starts and ends
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/room_audio.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. Soundboard loops get their show-mode or sleep gain only when synced (an edit, New or Open), so a loop started before go-live plays through the show at its old level: re-sync when effective_audio_env().show_running changes. The playlist, demo and start-from-spot do not start the next show's loops until edited. Undo and redo of a loop edit (SetSoundboardLoopsCmd) does not re-sync the voices. A custom loop sound is decoded on the thread that syncs. ffplay -autoexit is untested on Windows (the 3 s cap still stops it).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
