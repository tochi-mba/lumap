---
id: overhaul-p7-beat-cut-montage-studio
title: Wire Takes Browser and Beat-Cut ffmpeg montage export + soundtrack mux in Record Studio
status: open
priority: 3
area: record
files: [crates/lumap-app/src/editor/record/cut_music.rs, crates/lumap-app/src/editor/record/sound.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: [overhaul-p7-multicam-record-card-pull, overhaul-p7-mixer-autoshow-setlists]
added: 2026-12-12
---
Connect Batch 16 beat-cut montage planner into an end-to-end Takes & Beat-Cut Studio.

What & Why:
- `cut_music.rs` (`plan_beat_cuts`, `cut_filename`, `build_ffmpeg_trim_args`, `build_ffmpeg_concat_manifest`) has 0 callers outside unit tests; users have no takes browser, no `Wide` angle toggle, no quiet-bar threshold control, and no background `ffmpeg -c copy` executor + `record/sound::lay` audio muxer.

Changes:
1. Add a Takes Browser in Capture & Beat-Cut Studio scanning recorded takes, grouping multi-angle clips, marking `Wide` angle(s) and flash sync offsets.
2. Feed recorded `AngleSource`s + persisted `Score` `BarEnergy` into `plan_beat_cuts`, preview cut bar counts & transitions visually, adjust quiet-bar threshold, and execute background stream-copy trim/concat + `record/sound::lay` soundtrack mux into `<show> - take NN - cut.mp4`.

Done looks like:
- Integration test (and ffmpeg job test when available) producing a valid concat manifest, trimmed segments, and final cut filename with progress reporting and cancel support.
