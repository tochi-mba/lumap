---
id: hung-speech-helper-is-ended
title: A speech helper that stops answering is ended and started again
status: open
priority: 2
area: app
files: [crates/lumap-sources/src/voice/windows.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. Once a line takes longer than SILENT (20 s) the helper counts as dead, start() returns STOPPED and the card says Voice is not working until lumap restarts; the serve thread stays blocked in read_line and nothing can kill the process. LineHelper (live_input/input_helper.rs) has only exchange. Add a killer() to LineHelper, share the SpeechWorker child, store the killer in Link, and have WindowsSpeaker::start kill a silent helper so serve restarts it. Windows-only code: test through the fake helper, and check on the real machine.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
