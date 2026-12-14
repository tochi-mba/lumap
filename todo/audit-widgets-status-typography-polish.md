---
id: audit-widgets-status-typography-polish
title: Audit polish, what is left -- a real surface flash for FlashSurface
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-13
---
Done already: status and now-playing text fitted to its box with a proportional now-playing
layout and an art cache that cannot collide; centred 12-hour clocks, a wide Pulse face and
bright-room detail on every face; a proportional, room-readable arcade HUD font; the notice
glow keeping time with the project's own banner; Moon & sun at the show's Ambient location;
a Message board box on the phone remote; the weather widget fetching (through `curl`, on a
thread) when internet is turned on for it.

Still to do:
- A real surface flash for `RuleAction::FlashSurface` (belongs with the rules work in
  `crates/lumap-session/src/state/rules.rs`).
