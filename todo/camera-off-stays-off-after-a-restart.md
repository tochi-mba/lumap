---
id: camera-off-stays-off-after-a-restart
title: Turn the camera off: it stays off after a restart, as the hint says
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/camera_pill.rs, crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-22
---
Part 3 of hands-off-switch-while-live. The camera pill says of Turn the camera off "It stays off until you turn it on again", but the flag is live state only (the audit names live_gamepad.rs) and is forgotten when lumap starts again.

**Wanted:** camera off is kept in the settings of this computer, holds over a restart, and is said on the go-live sheet, so nobody wonders why zones do nothing. A room that starts with the computer respects it too.

**Done:** a test through the app: turn the camera off, start a new app with the same settings, the camera is not opened and the pill says it is off; turn it on, and it opens. camera_pill.rs may be held by another crew: check first.

## Docs & ADRs to update

- docs/rig/camera.md and the page that names Turn the camera off.
- docs/ordinary-names.txt for new names on screen; rebuild the site pages. No ADR expected.
