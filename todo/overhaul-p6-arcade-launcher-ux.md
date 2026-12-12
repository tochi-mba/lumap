---
id: overhaul-p6-arcade-launcher-ux
title: Build Interactive Arcade launcher, active canvas banner, canvas pointer steering & SFX cleanup
status: open
priority: 3
area: game
files: [crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-app/src/editor/state/game.rs, crates/lumap-app/src/editor/game_sfx.rs, crates/lumap-core/src/arcade/mod.rs, crates/lumap-core/src/game.rs]
depends: [overhaul-p1-stage-arbiter, overhaul-p6-multicontroller-roles-haptics]
added: 2026-12-12
---
Polish Room Breaker & built-in arcade playability, focus handling, audio hygiene, and single-surface edge cases.

What & Why:
- Single-surface `GameConfig::surface_id` normalization breaks `RoomBreaker::from_stage_kit` bounds check (`arcade/mod.rs:194-208`); canvas lacks pointer/drag steering (`canvas.rs:311`); switching to Map silently swallows clicks; `GameSfxPlayer` leaks temp WAVs in `%TEMP%` without drop cleanup or independent volume/mute; `quick_play_game` & `Restart` don't release UI focus.

Changes:
1. Build a clean Arcade Launcher grid + persistent top-of-canvas Active Play Banner (`Score | Wave | Launch | Restart | Mute SFX | Exit to Wall`), releasing UI focus reliably on Play/Restart and disabling `edit_on_wall` handles automatically during play.
2. Add direct canvas pointer/drag paddle steering; fix single-surface Room Breaker normalized layout; warn cleanly or auto-pause when switching to `Design` map tools.
3. Add `GameSfxPlayer` volume/mute control and reliable `Drop` cleanup of temporary WAV files.

Done looks like:
- Tests verifying single-surface Room Breaker stage layout, canvas pointer paddle steering, SFX mute/cleanup on drop, and zero handle overlay during active gameplay.
