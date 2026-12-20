---
id: phone-stores-are-capped
title: What a phone sends cannot grow lumap without end
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/sketchpad.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (remote). Stores grow with whatever a phone sends (sketchpad.rs 141-157; lumap-core arcade/lobby.rs 99-103; web/phones.rs 315-365, 497-523; auth.rs 270), and the frame thread takes the phone store's lock twice a frame while request threads write phones.json under it. Cap each store and write the file outside the lock. Also: a Guest's page is sent the sketch view built for the owner, with wall-item labels (control_room_ext.rs 298-338, wire.rs 125): build it per role.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md if a person would notice.
