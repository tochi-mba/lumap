---
id: companion-voice-mic-stt
title: Live microphone wake-word and STT input for AI Companion
status: open
priority: 2
area: companion
files: [crates/lumap-core/src/companion/mod.rs, crates/lumap-app/src/editor/state/companion.rs]
depends: []
added: 2026-12-10
---
Capture optional local microphone audio with push-to-talk or wake-word detection and forward speech transcripts to external companion agents via /api/companion/events while respecting mute and show-pause rules. Done when companion mic transcripts arrive as companion events without blocking render frames.
