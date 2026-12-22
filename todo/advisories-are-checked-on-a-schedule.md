---
id: advisories-are-checked-on-a-schedule
title: Known faults in the crates and in ffmpeg are looked for every week, not only on a push
status: open
priority: 3
area: ci
files: [.github/workflows/ci.yml]
depends: []
added: 2026-12-22
---
Split from osc-on-the-network-asks-who (audit 2026-12-22), checked by reading. cargo-deny runs only when CI runs: no workflow has a schedule, so a fault published in a quiet month is not seen. Nothing watches the pinned ffmpeg build (installer/fetch-ffmpeg.ps1). Done: a weekly free job runs the advisory check and opens or updates one issue, and says which ffmpeg version is pinned and how old it is.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice, and the page that describes it.
