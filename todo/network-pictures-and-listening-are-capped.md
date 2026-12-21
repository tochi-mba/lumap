---
id: network-pictures-and-listening-are-capped
title: Network camera pictures, the RTP splitter and song listening have size limits
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/sequence.rs]
depends: []
added: 2026-12-21
---
Left from pictures-have-a-pixel-limit (2026-12-21, which capped pictures, GIFs and sequences). A network camera JPEG is decoded before the size cap (netcam_http.rs); the RTP splitter and notification length have no caps; listening to a long song takes about 0.5 GB an hour.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
