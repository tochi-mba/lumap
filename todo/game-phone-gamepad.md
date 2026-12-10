---
id: game-phone-gamepad
title: Add phone remote touch controller mode for Game Mode
status: open
priority: 2
area: game
files: [crates/lumap-control/src/web.rs, crates/lumap-app/src/editor/state/game.rs]
depends: []
added: 2026-12-09
---
Extend the phone Wi-Fi remote (`lumap-control::web`) with a Gamepad view when Game Mode is active so players can steer the paddle, launch, and restart from any phone on the same Wi-Fi, with inputs routed to both built-in Room Breaker and external games over OSC. Done: web route tests and headless editor state tests.
