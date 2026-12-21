---
id: companion-view-waits-for-a-person
title: The companion's camera view leaves lumap only once a person has asked for it
status: open
priority: 2
area: ai
files: [crates/lumap-session/src/state/companion_view.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. maybe_publish_companion_view (companion_view.rs about 559-606) renders the live camera into /api/companion/view.png up to twice a second whenever the remote is on, the companion and its vision are on, the mode is LiveCamera, allow_camera_view is on and any client polled within 15 s; the MCP companion profile hands it on (lumap-control mcp.rs about 240). Nothing waits for a person to speak. Since 2026-12-21 a sent file cannot switch it on (this computer must agree), but an SDK or MCP client that polls gets the picture without anyone talking. Owner's decision: is that the meaning of the tick, or should the picture wait for a spoken or typed ask.

## Docs & ADRs to update

- docs/rig/camera.md; docs/developers/companion.md; CHANGELOG.md.
