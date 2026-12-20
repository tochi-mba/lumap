---
id: missed-pictures-crosscheck
title: Check the missed-pictures count against PresentMon on the rig
status: open
priority: 3
area: perf
files: [crates/lumap-session/src/missed.rs]
depends: []
added: 2026-12-20
---
The count of missed pictures is worked out from lumap's own frame gaps and the monitor's refresh rate. Compare it once on the real projector with what PresentMon reports for the projector window, light and heavy show, and write the difference into docs/developers/logs.md. A rig check: add a tryout card.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0005-flight-recorder.md; CHANGELOG.md if a person would notice.
