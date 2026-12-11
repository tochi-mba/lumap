---
id: panels-push-intents
title: Every panel control goes through intents, registered for parity
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/mod.rs]
depends: []
added: 2026-12-08
---
Plan docs/plans/lab-ui-parity.md PR 8a-8d: each step's controls push Intents; a CONTROLS registry and a kittest walk that fails on an unregistered or duplicate label; OSC, MIDI, remote and zones get their own By. Done: no Pending entries left.
