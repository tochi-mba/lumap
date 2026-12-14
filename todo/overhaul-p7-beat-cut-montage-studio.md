---
id: overhaul-p7-beat-cut-montage-studio
title: Beat cut across several cameras - flash sync offsets per angle in the takes browser and the cut
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/montage.rs, crates/lumap-sources/src/recorder/takes.rs, crates/lumap-sources/src/recorder/multicam.rs, crates/lumap-app/src/editor/panels/steps/record_cut.rs]
depends: [overhaul-p7-multicam-record-card-pull]
added: 2026-12-12
---
The one-camera half is done: takes keep a beat map (`recorder/beats.rs`,
`<take>.beats.json`), the Show step's *Takes and beat cut* section lists takes
(`recorder/takes.rs`, grouping `<show> - take NN - <camera>.mp4` files with a *Wide* tick
each), plans the cut over the persisted score with a quiet threshold, *Leave out quiet bars*
and a preview strip, and makes it on a thread (`recorder/montage.rs`: `-c copy` trims on
whole-second keyframes, concat, the songs laid under it when the take is silent) into
`<show> - take NN - cut.mp4` with progress and cancel.

What is left needs several cameras recording at once (the multicam chain):

1. Flash sync offsets: when a take has several angles, find each angle's leading
   `SYNC_FLASH_CODE` (`multicam::detect_flash_start_frame` over the angle's first seconds, or the
   offsets the multi-angle recorder writes) and feed them as `AngleSource::sync_offset_secs`.
   Today `montage::plan` takes every angle to have started with the show's camera (offset 0),
   and only the show's camera has a beat map. Snapping to keyframes must then happen per angle
   (an angle with an offset has its own keyframe grid), and the music under a piece from another
   angle must follow that angle's offset.
2. Show each angle's flash offset (or "no flash found") beside its *Wide* tick in
   `panels/steps/record_cut.rs`.
3. Done looks like: a test that records parallel fake-camera angles with the multi-angle
   recorder, finds their flash offsets, and cuts across them (pieces from each angle trimmed
   at `bar + offset`), plus a UI test choosing the wide angle of a two-camera take.
