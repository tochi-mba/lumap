---
id: recorder-writes-off-the-frame
title: The recorder's sidecar writes and the takes scan leave the frame and UI threads
status: open
priority: 2
area: recording
files: [crates/lumap-sources/src/recorder/mod.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. Recorder::poll_with writes each film's beat map and sync sidecar (recorder/mod.rs about 628 and 707) on the frame loop when a take ends, even after the disk was found hung (job.killed): move them to the thread that lays the sound and skip them when killed; check what recorder/tests.rs expects on disk straight after poll. takes::scan (takes.rs about 120, a read_dir plus metadata) runs on the UI thread from lumap-app record/cut.rs about 40 and record_cut.rs about 138: scan on a thread.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
