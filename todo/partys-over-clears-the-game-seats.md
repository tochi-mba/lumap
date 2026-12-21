---
id: partys-over-clears-the-game-seats
title: Party's over also empties the game's seats and crowd
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/player_seats.rs]
depends: []
added: 2026-12-21
---
Review 2026-12-21. After Party's over, QR game players keep their lobby seats until the 20 s quiet-phone release, so the game pauses and holds their seats. Clear seats and crowd at once. Crowd phones that have gone quiet are skipped but never removed, so crowd_count still counts them. The button is one click with no confirmation and makes printed QR codes dead: consider asking once.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
