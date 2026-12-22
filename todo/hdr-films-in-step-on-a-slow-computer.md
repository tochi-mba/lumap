---
id: hdr-films-in-step-on-a-slow-computer
title: An HDR film keeps up with its clock at 1080p
status: open
priority: 2
area: media
files: []
depends: []
added: 2026-12-22
---
Bringing HDR down to a projector (zscale and tonemap in crates/lumap-sources/src/video/mod.rs, build_filter_chain) is done in floating point on the processor. Measured 2026-12-22 on a shared 4-core machine with ffmpeg 6.1: 120 pictures of 1080p took 8.4 to 9.1 s (13 to 14 a second; 9.6 to 13.2 s with the chain before), so a phone's 30 a second film would jump to stay in step there. Not measured on a show computer or with the bundled ffmpeg. Wanted: measure there first; if it is late, decode an HDR film no larger than the wall needs, or make a ready copy (films-made-ready). Done: a 1080p HDR film at 30 a second plays 60 s without a jump on the show computer, or its settings say why it cannot. No new UI unless it stays late.

## Docs & ADRs to update

docs/design/media.md if a limit is said there; CHANGELOG.md.
