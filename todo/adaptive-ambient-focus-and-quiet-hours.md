---
id: adaptive-ambient-focus-and-quiet-hours
title: Focus and Do Not Disturb mode freezes follower swaps, silences companion voice, and softens wall toasts
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/ambient.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-control/src/web/routes.rs]
depends: []
added: 2026-12-18
---
When reading, coding, or watching a movie in a reactive room, walking briefly to grab water or getting a low-priority notification should not chase you with shifting screens, spoken companion commentary, or bright wall banners.

The plan: One-tap Focus / Do Not Disturb switch across the whole spatial OS with clean state restore when turned off.

**What:**
1. Add a toggleable **Focus / Do Not Disturb** mode (`#[serde(default)]`, no `SCHEMA_VERSION` bump) accessible from the top/Ambient workspace, phone remote Room tab, controller shortcut, and IFTTT rule action/OSC parameter.
2. While Focus is active: pause non-pinned follower surface switches (holding them calmly where they are without losing zone tracking), mute automatic companion TTS & chimes while keeping critical safety notices, and replace pop-up `WallToast` banners with a quiet low-contrast corner indicator dot.
3. Turning Focus off smoothly resumes normal follower tracking and companion feedback without jarring jumps.

**Files:** `lumap-core/src/ambient.rs`, `lumap-session/src/state/ambient.rs`, `lumap-session/src/state/companion_runtime.rs`, `lumap-control/src/web/routes.rs`.

**Needs:** `follower-slots-and-zone-overrides`, `projector-friendly-night-and-sleep-winddown`.

**Done when:** Unit tests verify follower movement freezes during Focus and resumes on exit, companion TTS stays silent while safety warnings remain visible, wall toasts downgrade to a quiet dot, and `.lumap.toml` + phone remote round-trip cleanly.
