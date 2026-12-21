---
id: path-light-over-an-ambient-look
title: Path Light is not black over an ambient look
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/helpers.rs]
depends: []
added: 2026-12-21
---
Wiring review 2026-12-20: Path Light is black over an ambient look (helpers.rs about line 125 against state/ambient_night.rs about line 459): the two disagree on what the glow is laid over. Split from go-by-name-clears-the-countdown, whose cue half is done.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; docs/ambient/automations.md.
