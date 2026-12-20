---
id: consents-stay-on-this-computer
title: Camera, microphone and internet consents do not travel in a show file
status: open
priority: 1
area: core
files: [crates/lumap-session/src/state/companion_view.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (core). companion.allow_camera_view, mic.enabled and a widget's allow_internet are read straight from the project (companion_view.rs 199, 571; camera_use.rs 139), so a show someone sent arrives with consent given. Keep them per computer or ask on first open. Unverified: whether a camera picture leaves before a person talks to the companion.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
