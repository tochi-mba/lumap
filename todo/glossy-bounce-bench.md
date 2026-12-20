---
id: glossy-bounce-bench
title: A glossy thing's sharp reflection is not taken for direct light
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/graycode_direct.rs]
depends: []
added: 2026-12-20
---
The direct-light rule holds when bounced light is smooth compared with 64 px stripes. A narrow mirror-like reflection that keeps structure at 32 to 64 px pushes the direct estimate up, and a flipped bit then reads wrong. Add a bench with such a bounce and decide whether the glow check or a wider set of stripe pairs should catch it. Both graycode_direct.rs and graycode_softread.rs also hard-code 250 as clipped.

## Docs & ADRs to update

- docs/plans/one-scan.md, docs/rig/scan.md or scan-details.md where a person would notice; CHANGELOG.md.
