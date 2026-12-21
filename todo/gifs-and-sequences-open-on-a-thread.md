---
id: gifs-and-sequences-open-on-a-thread
title: GIFs and picture sequences open on a thread when a show opens
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/sequence.rs]
depends: []
added: 2026-12-21
---
Left from opening-a-show-does-not-stall (2026-12-21). SequenceSource::open decodes a whole GIF (Clip::load_gif) on the calling thread; give it an open_background like StillSource's, wire it into reload_diff_with beside Video and Image (source_set.rs is at 998 lines: new file), then add Sequence to opens_late in state/open_later.rs. Also: the first HDR film runs ffmpeg -filters (supports_tonemap, 5 s limit) on whatever thread polls it (video/mod.rs poll_probe): move it to the probe thread. Not looked at: the content thread's Reload stall (content_thread.rs) and the recorder sidecar writes and takes scan on the frame thread (recorder/mod.rs).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
