---
id: lost-graphics-device-restarts
title: A lost graphics device starts lumap again instead of leaving the wall dead
status: open
priority: 1
area: show
files: [crates/lumap-session/src/recover.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20, plausible, not seen on a real device loss: wgpu swallows device-lost errors and egui-wgpu skips frames, so there is no panic and the heartbeat keeps beating while the wall is dead (recover.rs 149-156, lumap-app editor/flight.rs 112-123). Have the device-lost callback call start_again (a recover::after_device_lost), with a test of the decision.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
