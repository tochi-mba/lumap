---
id: game-mode-follows-hands-by-itself
title: Game Mode alone does not follow hands, though its tick box says so
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/live_hands.rs]
depends: []
added: 2026-12-22
---
Found while writing the TouchDesigner starter (2026-12-22): with Game Mode on and nothing else that needs hands, the hands are not followed, so nothing is sent to an engine. The tick box in the game kit promises it.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
