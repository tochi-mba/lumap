---
id: glare-reads-the-sensor-not-the-normalised-white
title: Glare and clipping are judged on what the sensor saw
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/doubt.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). The glare and clipping rules read the exposure-normalised white.png as the sensor's (doubt.rs 294-299, realign/dots.rs 68-70): multiply by the saved white gain. Rig gain not measured. Also: what the pair check finds at the end reaches nobody, so a stream frozen mid-scan is saved as a success (scan/story.rs 178-195, verify.rs 572-585): write a trouble line into the scan's stats.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
