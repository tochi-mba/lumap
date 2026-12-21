---
id: save-as-keeps-the-other-shows-autosave
title: Save As onto another show's file keeps that show's autosave
status: open
priority: 2
area: session
files: [crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-21
---
Editor::save_as calls autosave::discard(path) for the file it writes. When that file is another show's, its autosave (possibly the only copy of unsaved work there) is deleted. Keep it, or offer it, unless it is this window's own recovery.

## Docs & ADRs to update
docs/rig/scan-details.md or the saving page if the wording changes.
