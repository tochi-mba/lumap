---
id: custom-wall-loop-sounds
title: A custom wall loop sound plays in any format, decoded off the frame thread
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/soundboard.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. resolve_soundboard_loop_clip calls load_custom_sfx(None, ..), so only a WAV is decoded and any other format quietly plays rain; the decode runs on the frame thread (cached_soundboard_loop_clip, soundboard.rs about 279) and docs/ambient/sound.md line 39 says it is in the background. Decode on a thread with real Tools, skip the loop until ready, and add a counter to WallLoopsKey (state/room_loops.rs) so the per-frame check starts it. Moving a surface or output does not move a playing loop's place until the next loop edit: add a hash of the loops' surfaces to the key.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
