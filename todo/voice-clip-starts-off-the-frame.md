---
id: voice-clip-starts-off-the-frame
title: A voice clip is read and started off the frame thread
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/voice.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. VoicePlayer::start_wav reads the WAV with std::fs::read and calls out.start on the frame thread; when the mixer is unavailable that is Ffplay, which spawns a process there. VoicePlayer::drop cleans the cache folder and PosixSpeaker::say creates a folder on the caller's thread. A speech helper hung for ever is never killed (LineHelper has no kill hook). The camera's Slot and the two screens slots could share live_input/newest.rs. docs/interactive/companion.md 54-57 should say a late line is skipped.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
