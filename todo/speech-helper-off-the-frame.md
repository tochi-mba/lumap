---
id: speech-helper-off-the-frame
title: The companion's speech helper is written to off the frame thread
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/voice.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21, a lead for freeze-after-telling-the-companion. WindowsSpeaker::say (voice.rs about 368-393) starts the helper if needed and does a blocking writeln and flush to its stdin on the frame thread; ensure_started and shutdown are unchecked too. Give it a writer thread with try_send as gamepad/mod.rs has. voice.rs is at 998 lines: split first.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
