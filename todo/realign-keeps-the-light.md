---
id: realign-keeps-the-light
title: The scan results tell a shadow lit by bounced glow from a dark one
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-20
---
The results' unreached layer shades a glowing shadow and a dark one alike. A softer tint where glow.png marks it would tell the person that a pale wall is lighting the shadow, and what to cover. (The other half of this task is done: a put-back's carried scan keeps the scan's direct light and glow, follow/realign.rs carried_light, with the test a_put_back_keeps_the_scans_direct_light_and_glow.) Check while here that every other place that builds a ScanData from an older one (shift, reorient, adopt, merge, multicam) keeps or honestly drops the light.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md.
