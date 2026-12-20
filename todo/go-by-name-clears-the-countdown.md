---
id: go-by-name-clears-the-countdown
title: GO a cue by name during the countdown does not jump back to cue 1
status: open
priority: 1
area: show
files: [crates/lumap-session/src/state/music.rs]
depends: []
added: 2026-12-20
---
Wiring review 2026-12-20 (153 claims sampled, 17 not true as written; 356 public items with no production caller). Two GO paths, one ignores the countdown (music.rs 54 against 163): GO a cue by name during the countdown and at zero the show jumps back to cue 1. Clear the countdown in cue_go. Also Path Light is black over an ambient look (helpers.rs 125 against state/ambient_night.rs 459): take master from the night project.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
