---
id: a-woken-laptops-clock-does-not-jump
title: After sleep, the show's clock does not jump ahead
status: open
priority: 2
area: show
files: [crates/lumap-app/src/editor/frame.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22: frame.rs takes now.duration_since(self.started), so a laptop that slept for an hour wakes with every look and timer an hour ahead. Decide what each clock should do (looks go on where they were, wall clocks jump) and test it.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
