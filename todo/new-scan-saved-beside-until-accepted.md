---
id: new-scan-saved-beside-until-accepted
title: A new scan does not overwrite the old one until it is accepted
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/workers.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). A new scan overwrites the old scan's folder before it is accepted (workers.rs 115, data.rs 684-706): cancel during Decoding, a failure on projector 2 or a closed review leaves disk and memory on different scans. Save beside and swap in at adoption. Also: shows made from a saved spot share its scan folder and stale views/ are read as part of a new scan (mappings.rs 423-434, data.rs 702-704): copy on apply into a fresh folder and clear what a save no longer has.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
