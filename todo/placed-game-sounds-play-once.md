---
id: placed-game-sounds-play-once
title: A placed game sound plays once while a built-in game runs
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/room_audio.rs]
depends: []
added: 2026-12-21
---
Found in game-mode-one-road (2026-12-21). /game/sound/place plays twice while a built-in game runs, through pending_sfx as well as the room mixer. Also room_audio.rs, game_sfx.rs and steps/camera.rs still call the waiting available() on the frame thread: use available_now().

## Checked against the bar (2026-12-22)

What is wanted, in plain words: a game maker (or another app) can ask for a sound at a place on
the wall with the OSC message `/game/sound/place`. While one of lumap's built-in games is
running, that sound is heard twice, a moment apart. Separately, three places ask the sound
mixer whether it is ready with the call that can wait, on the thread that draws the picture, so
a slow sound card can hold a frame.

Where it lives (seen by grep, 2026-12-22): `/game/sound/place` is handled in
`crates/lumap-app/src/editor/live_camera_osc.rs` (about 956) and listed in
`panels/steps/osc_addresses.rs` (501); the queue is `pending_sfx` in
`crates/lumap-session/src/state/game.rs` (179) and `state/game_dev.rs` (448); the room mixer is
`crates/lumap-session/src/state/room_audio.rs`, which calls the waiting `available()` at 488,
548, 562 and 686. The call that does not wait is `available_now` in
`crates/lumap-sources/src/audio/mixer_aside.rs` (83). Grep found no `.available()` in
`state/game_sfx.rs` or `panels/steps/camera.rs` today: check whether those two were already
mended.

No new UI: nothing a person sees changes; they hear one sound where there were two. No words,
no settings.

Done looks like: a session test starts a built-in game, sends `/game/sound/place "brick 0.2 0.5
1"` through the OSC door and counts one play on the fake output (`FakeOut`); a test (or a
grep-style check) that nothing on the frame thread calls the waiting `available()`. CHANGELOG
line under fixes.

Size: one change.

## Docs & ADRs to update

docs/interactive/game-mode.md if what is heard changes.
