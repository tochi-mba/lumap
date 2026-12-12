---
id: overhaul-p9-phone-remote-2
title: Upgrade Phone Remote to SSE sync, Wake Lock, role QR links, Hold-to-Blackout & complete Ask tab
status: open
priority: 3
area: remote
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/assistant.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, tests/remote/remote.test.mjs]
depends: [overhaul-p0-security-trust-updater, overhaul-p1-command-bus]
added: 2026-12-12
---
Transform the Phone Remote from 500ms/800ms triple polling into a snappy, live-synced PWA mobile console.

What & Why:
- Triple polling wastes battery & bandwidth (`RemoteState` serializes `companion_zones`, `companion_events`, and 64-item `assistant` history unused by `poll()`); `post()` swallows HTTP errors; slider/color pickers flood POSTs (3 POSTs per color tick); touch cancel traps `dragging`; `#ambient-style-pack` `<select>` is unstyled light-mode OS widget; `/api/light` is dead; Ask tab lacks Stop button, Enter submit, spinner, budget cap bar, `uses_photo` badge, Undo, and session-reset `askSince` recovery; no Wake Lock, PWA manifest, role QR links (`?role=room|show|guest|game`), Hold-to-Blackout, or LAN NIC picker.

Changes:
1. Replace 500ms/800ms polling with single SSE (`/api/v1/events`) diff stream + `visibilitychange` backoff + error toasts + slim non-blocking Reconnecting banner + Wake Lock + micro-haptics.
2. Add role-scoped QR presets (`room | show | guest | game`), Copy URL, multi-NIC IP selector (avoiding VPN/WSL bridges), context-adaptive bottom thumb bar with `"Hold to Blackout"`, compact flex tabs + notification dots, styled `<select>`, throttled sliders, atomic `/lightbar/rgb`, and `pointercancel` cleanup.
3. Complete Ask tab (Stop button, spinner, `read_only` banner, budget progress, `uses_photo` warning, quick-prompt chips, Hold-to-Talk Voice button, `latest_seq` reset recovery, Undo), remove unused bloat from `/api/state`, and update `tests/remote/remote.test.mjs` for 5 tabs + auth/SSE.

Done looks like:
- Updated `tests/remote/remote.test.mjs` passing with 0 failures, live SSE push round-trip test, and responsive layout verified at 360px & 720px.
