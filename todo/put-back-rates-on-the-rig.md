---
id: put-back-rates-on-the-rig
title: Measure how often Put it back is right on the real rig
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/realign/rates_tests.rs]
depends: []
added: 2026-12-20
---
The 95 % what-moved rate and the zero false alarms come from drawn rooms. Log the verdicts from real knocks and daylight changes on the rig (tryout/bump-the-projector-and-put-it-back.md), compare, and write the figures into docs/rig/alignment.md.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
