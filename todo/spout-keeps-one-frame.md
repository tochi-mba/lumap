---
id: spout-keeps-one-frame
title: Spout frames do not pile up while content is not polled
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/live_input/spout.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. The Spout receiver's unbounded channel fills at about 500 MB/s during any scan, align or put-back, when polling is skipped (spout.rs 237, 269-279; app editor/frame.rs 20-30). Replace it with a one-frame slot. Windows-only, not run.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
