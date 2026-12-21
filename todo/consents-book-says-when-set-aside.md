---
id: consents-book-says-when-set-aside
title: An unreadable consents book is said on screen, and two lumaps do not lose each other's ticks
status: open
priority: 2
area: app
files: [crates/lumap-session/src/consents.rs]
depends: []
added: 2026-12-21
---
Left from review 4 (2026-12-21). A consents book that does not parse is set aside and counts as nothing agreed, but the person is told only in the log: say it in the status line. Two lumap processes writing the book at once can lose each other's changes. wgpu validation panics still count as graphics faults for the restart guard (recover/card.rs); only the three-in-thirty-minutes cap bounds them.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
