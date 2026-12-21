---
id: deferred-to-shell-steps-say-so
title: A Co-Pilot step lumap cannot run from the bus does not report success
status: open
priority: 2
area: assistant
files: [crates/lumap-session/src/state/command_bus.rs]
depends: []
added: 2026-12-21
---
Found in companion-yes-that-can-never-work (2026-12-21). Save, ToggleProjectors and ApplyRoomEffect return 'deferred-to-shell' from the command bus, so a plain Co-Pilot step reports success and nothing happens. Run them for real through the app, or refuse with a plain sentence.

## Docs & ADRs to update

docs/developers/companion.md.
