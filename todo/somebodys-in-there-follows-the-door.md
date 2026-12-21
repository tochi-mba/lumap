---
id: somebodys-in-there-follows-the-door
title: Somebody's in there: the light follows its door
status: open
priority: 2
area: library
files: [crates/lumap-core/src/behind_door.rs]
depends: []
added: 2026-12-21
---
Left from look-somebodys-in-there (2026-12-21). The light's surface is grown from the door once. Regrow it when the door's corners move, remove it when the door is deleted, and take it away when the look is taken off from the light's own tile (today that blacks it and leaves it in place). Through the command bus a refused door answers 'Look was not applied.' instead of the plain reason: command_bus.rs is at the line limit.

## Docs & ADRs to update

docs/design/somebodys-in-there.md.
