---
id: pictures-have-a-pixel-limit
title: A huge photo, GIF or network picture is refused before it is decoded
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/sequence.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. Photos, sequence frames and GIFs decode with no pixel limit (sequence.rs 79-113, 216-233; a 600-frame 720p GIF is 2.2 GB); network JPEGs are decoded before the size cap (camera/netcam_http.rs 93-100); the action camera's RTP splitter has no cap after its first header (camera/actioncam_rtp.rs 402-429); a notification's length is uncapped (live_input/notices.rs 294-303); listening to a very long song takes about 0.5 GB an hour (audio/mod.rs 124-145). Read dimensions first and cap each.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
