---
id: offline-intents-through-the-bus
title: What the companion does from an offline phrase goes through the command bus
status: open
priority: 3
area: companion
files: [crates/lumap-session/src/state/companion_tell.rs]
depends: []
added: 2026-12-20
---
Offline phrases pass the same rights gate but change the room through their own helpers, so they miss the audit log and live policy. Map the room-changing intents to bus commands sent as Actor::Companion. Also: sync_companion_tonight stores history.top_mark(), which can belong to an older step, so undoing one line can mark another undone: store the mark made for that step.

## Docs & ADRs to update

- The page that explains it (docs/rig/scan-details.md, docs/interactive/companion.md or docs/interactive/phone-remote.md); CHANGELOG.md.
