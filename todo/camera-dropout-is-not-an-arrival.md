---
id: camera-dropout-is-not-an-arrival
title: A camera dropout in an empty room is not someone arriving
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_presence.rs]
depends: []
added: 2026-12-21
---
Found by the review behind try-then-go-live-keeps-the-show and left when that task was split: when the camera drops out and comes back in an empty room, the presence watch counts it as someone arriving, so arrival rules fire with nobody there. Verify in ambient_presence.rs and rules_watch.rs, make a gap in frames never count as an arrival, and test through the rules watch.

## Docs & ADRs to update
docs/ambient/automations.md if the arrival wording changes.
