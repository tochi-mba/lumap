---
id: opening-a-show-does-not-stall
title: Opening a show or the setlist's next show does not open every film on the frame thread
status: open
priority: 1
area: sources
files: [crates/lumap-session/src/state/mod.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. state/mod.rs 632-638 and app editor/playlist.rs 259 open every film, photo and GIF on the frame thread; Reload on the content thread stalls all content (content_thread.rs 728-751). Use the background opens that exist. Also recorder sidecar writes and the takes scan run on the frame thread (recorder/mod.rs 606-611, 686-690).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
