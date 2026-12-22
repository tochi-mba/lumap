---
id: rumble-goes-through-the-command-bus
title: Controller rumble from rules goes through the command bus
status: open
priority: 3
area: game
files: [crates/lumap-session/src/state/quiet.rs]
depends: []
added: 2026-12-22
---
Left by the week-long room work of 2026-12-22: rumble asked for by a rule still skips the bus, so quiet hours and the log do not see it the same way as every other command. Route it through /game/rumble. Also from there, wanted and on no list: pixel drift for a picture left up for days, and one shared PowerShell helper in place of several.

## Docs & ADRs to update

- none unless the behaviour a person sees changes.
