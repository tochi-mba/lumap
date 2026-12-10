---
id: ui-phone-remote-parity
title: Restyle Phone Remote to REX theme with Companion, Automations, Ambient controls, and touch/DOM fixes
status: open
priority: 2
area: control
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/state/control.rs]
depends: []
added: 2026-12-10
---
Restyle remote.html from off-brand cyan/red CSS to the REX dark palette (INK/PANEL/RAISED/SIGNAL/LIVE) with a sticky bottom GO and Blackout bar and mobile tabs (Show, Room, Companion, Game). Wire existing backend endpoints into mobile UI: AI Companion (toggle, mood chips, quick Say/Card, tap-to-move wall pad, optional view thumbnail), Automations (POST /api/notify quick trigger), Ambient level/hold/enabled plus per-output/surface visibility toggles, and /cue/stop. Fix 500ms cue-list DOM thrashing (stop replaceChildren() dropping taps), prune deleted sliders, and change Gamepad Left/Right to pointerdown/pointerup continuous steering. Complements phone-remote-lamp. Done when Phone Remote matches lumap visual identity and controls live shows, room, companion, and games smoothly on mobile.
