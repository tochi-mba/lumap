---
id: room-breaker-easier-to-play
title: Room Breaker is playable by anyone: difficulty, a slower start, aim help
status: open
priority: 2
area: game
files: [crates/lumap-core/src/arcade/mod.rs, crates/lumap-session/src/state/game.rs, crates/lumap-app/src/editor/panels/steps/gamepad_ui.rs]
depends: []
added: 2026-12-14
---
The user finds Room Breaker super hard (2026-12-14). The ball starts at 0.62 of the field a second and reaches 1.15, on a paddle 0.16 wide, projected on a wall the player stands beside. Add a difficulty (Chill, Normal, Arcade; Chill the default) as a /game parameter: Chill starts near 0.38, caps near 0.7, uses the wide paddle, gives 5 lives, speeds up per wave and not per hit, and draws a faint line where the ball will land. Paddle from the stick should be position-like with easing, not raw velocity. Done: core tests that Chill's ball never exceeds its cap and that the landing line matches where the ball crosses the paddle row.
