---
id: off-the-frame-leftovers
title: The rest of the slow work on the frame thread, and a sound that cannot be decoded is said
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/audio/mixer_aside.rs]
depends: []
added: 2026-12-21
---
Left from input-helper-off-the-frame and sound-probes-off-the-frame (2026-12-21). An ambient sound that cannot be decoded is now only logged (mixer_aside.rs): the status-line sentence for it was lost when decoding moved to a thread; say it again when the failure arrives. The camera list has no timeout (live_input/camera/). The netsh Re-test in lumap-app, the camera stop's kill-and-wait (camera/ffmpeg.rs) and the recorder's encoder trial (record/mod.rs trial()) still block or have no time limit. A PowerShell input helper stuck on one line is reported but never killed. The 2000-character cap on say (voice.rs is at 998 lines; web/routes.rs).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
