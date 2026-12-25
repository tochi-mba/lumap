---
id: placed-game-sounds-play-once
title: A placed game sound plays once, not again through the built-in game's sounds
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/game_dev.rs, crates/lumap-app/src/editor/live_camera_osc.rs]
depends: []
added: 2026-12-21
---
What a person hears: with a built-in game running, `/game/sound/place` is heard twice. Proved
2026-12-22 by a session test (kept below, not in the tree because it fails): one message gives
one sound on the room's mixer and one more in the game's queue. With no game running it is worse:
nothing empties the queue, so up to 32 old sounds are all played when a built-in game next starts.

Why: `game_sound_place_control` in `crates/lumap-session/src/state/game_dev.rs` pushes the sound
to `game.pending_sfx` and then also calls `play_placed_sfx` (the room's mixer). The app hands
`pending_sfx` to its own `GameSfxPlayer` every frame a built-in game runs (`shortcuts.rs`,
`take_game_sfx`).

What to do: take the push to `pending_sfx` out of `game_sound_place_control` (the mixer is the
documented road, and `/lumap/stage/audio/sfx_at` already uses only that). The fifth value of
`resolve_sound_place_packet` is then unused there. The test at the end of `live_camera_osc.rs`
in lumap-app asserts that `take_game_sfx()` holds one sound after the message: that pins this
very fault, so make it assert none, and keep its `/lumap/stage/audio/mix` check.

Not to do: leaving `room_mixer` out while a built-in game runs would silence `sfx_at`, which has
no other road.

Done looks like: beside `placed_game_sounds_over_osc_play_on_the_rooms_one_mixer` in
`game_switch_tests.rs`, a test that uses a headless mixer, calls `start_builtin_game()`, empties
`take_game_sfx()`, sends `/game/sound/place "brick 0.2 0.5 1"` over OSC, and finds
`(mixer.active_channels(), take_game_sfx().len()) == (1, 0)` (today it is `(1, 1)`); and one that
sends the message first, starts the game after, and finds the queue empty. CHANGELOG line under
Fixed. No new UI and no words.

Done already: `room_audio.rs` no longer asks the mixer with the call that waits.

Still waiting on the frame thread, not in this task's two files: `available()` in
`GameSfxPlayer::default` and `play_all` (`crates/lumap-sources/src/game_sfx.rs`), and in
`panels/steps/camera_aim.rs` (which took over the sound from `camera.rs`). Use `available_now()`,
and see that nothing which must sound later is dropped for good.

## Docs & ADRs to update

None: docs/interactive/game-mode.md already says placed sounds play on the room's one mixer.
