---
id: mote-reads-the-room-mood
title: Mote's mood and pose come from the room's mood
status: open
priority: 3
area: companion
files: [crates/lumap-core/src/companion/mood.rs]
depends: []
added: 2026-12-20
---
Left from companion-somebody-is-in-there: MoodState::suggested_pet_mood and suggested_pet_pose have no caller, so Mote is only set by hand. Drive Mote from them. Done when a test with a simulated evening sees Mote's pose and mood change, and docs/developers/companion.md says so again.

## Docs & ADRs to update

- The page that describes it under docs/, docs/terms.json for new names, CHANGELOG.md.
