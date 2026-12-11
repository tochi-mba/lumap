---
id: companion-avatar-rigging
title: Rigged sprite-sheet and animated portrait expressions for AI Companion
status: open
priority: 2
area: companion
files: [crates/lumap-core/src/companion/mod.rs, crates/lumap-sources/src/companion.rs]
depends: []
added: 2026-12-10
---
Support multi-frame sprite sheets and layer-based mouth/eye/head rigging for uploaded AI Companion characters so lip-sync, blinking, and mood transitions animate smoothly alongside static PNG/JPEG portraits. Done when sprite-sheet avatars drive lip-sync and mood frames cleanly in CompanionFrameSource.
