---
id: queued-join-after-partys-over
title: A join queued just before Party's over does not seat a dead guest
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/types.rs]
depends: []
added: 2026-12-21
---
Left from partys-over-clears-the-game-seats (2026-12-21). A guest's GameJoin queued before Party's over, handled after the seats were emptied, sits a dead guest until the 20 s quiet release. Tag GameJoin and GameInput with the party count and drop stale ones.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
