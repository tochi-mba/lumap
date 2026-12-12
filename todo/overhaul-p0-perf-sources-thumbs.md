---
id: overhaul-p0-perf-sources-thumbs
title: Stop dormant source waking, Room Breaker leak/freeze, and 1080p UI downscales
status: open
priority: 1
area: perf
files: [crates/lumap-app/src/editor/thumbs.rs, crates/lumap-app/src/editor/focus_view.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/state/game.rs, crates/lumap-sources/src/lib.rs, crates/lumap-sources/src/video/mod.rs]
depends: []
added: 2026-12-12
---
Eliminate idle CPU/RAM burn and live Room Breaker freeze bugs in source polling, thumbnails, and video buffers.

What & Why:
- `frame.rs:17-27` wakes all project sources every 200ms in Step 3 (`LET_GO = 2.0s`), keeping unassigned `ffmpeg` videos and `RoomSource` physics permanently alive; `frame.rs:410` spins at 60 FPS whenever any live source exists.
- `thumbs.rs:42-71,129-158` runs a full 1080p CPU box filter on the UI thread whenever a source frame updates; `steps/watch.rs:228-244` uploads full-res camera frames without `downscale_rgba`.
- `content_widgets.rs:154-181` synchronously opens all 8 OS feeds on Step 3 init; `content.rs:766` ignores `power.pause_previews`.
- `shortcuts.rs:43-71` wraps `apply_gamepad` and `tick_builtin_game` in `if game_active && !typing`, freezing Room Breaker whenever a UI input has focus. `stop_builtin_game()` (`state/game.rs:317-329`) leaves `GAME_SOURCE_ID` alive in `self.sources` rendering 960x540 at 60 FPS forever, and `poll_game_source()` ignores `poll_shown` predicates (`lumap-sources/src/lib.rs:680-692`), causing double CPU renders.
- `video/mod.rs:271-281` `Arc::try_unwrap` fails against `SourceSet`/`GpuRenderer` clones, allocating 8.3 MB/frame; `focus_view.rs:52` defaults `FocusView::preview` to `true`.

Changes:
1. Replace Step 3 `poll_all` with lazy visible-tile poster frames; restrict 60 FPS repaints to shown active outputs/inspector; default `FocusView::preview = false`.
2. Switch `thumbs::get` and `watch.rs` camera previews to strided/throttled downscaling (<= 4 Hz thumbnails) and lazy/async widget previews respecting `power.pause_previews`.
3. Separate `!typing` keyboard gating from gamepad/simulation ticks in `shortcuts.rs`; remove `GAME_SOURCE_ID` from `sources` on `stop_builtin_game`; implement `SourceSet::poll_one`; fix double Room Breaker poll.
4. Fix `VideoSource` buffer pool recycling using a bounded slot ring independent of `Arc::try_unwrap`.

Done looks like:
- Unit/integration tests verifying `stop_builtin_game` removes `GAME_SOURCE_ID` and drops active count, Room Breaker continues ticking while a `TextEdit` is focused, and unused videos stay resting with 0 decode churn.
