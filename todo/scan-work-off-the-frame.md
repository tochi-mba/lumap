---
id: scan-work-off-the-frame
title: A close-up and a camera slot check do not freeze the app
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/lab/closeup.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). Seconds of scan work run on the frame thread (lab/closeup.rs 168, panels/steps/camera_slots.rs 467-472): use the store's worker. Time not measured.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
