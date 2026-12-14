---
id: remote-presence-resume-auto
title: Phone remote: presence badge and Resume Auto button
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/assets/remote.js, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-14
---
The manual override (docs/presence.md) is reachable from OSC (/ambient/resume, /ambient/override) and a remote Param sent by the page, but the remote page shows neither the presence state nor the override. Add presence_state and override (bool plus its line) to RemoteAmbient, show them on the Ambient section of remote.html, and a Resume Auto button that sends /ambient/resume for the Full and Room roles (roles.rs). Done: tests/remote covers the button and the badge; a remote state test covers the new fields.
