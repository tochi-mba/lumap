---
id: a-sent-shows-widget-files-ask-first
title: A show someone sent asks before a widget puts a local file on the wall
status: open
priority: 2
area: session
files: [crates/lumap-sources/src/widget/files.rs]
depends: []
added: 2026-12-21
---
Owner's decision needed. A sent show can point a To-do, Day agenda or Kinetic lyrics widget at any local text file (.. and symlinks allowed) and it is on the wall, and readable by MCP and the lab, with nothing asked. Options: a tick per widget file in the consents book like camera and internet; or only files beside the show. Found by the review of the owner-only widget path change, 2026-12-21.

## Docs & ADRs to update
docs/design/widgets.md, docs/rig/camera.md (consents).
