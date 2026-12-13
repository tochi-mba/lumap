---
id: ux-clarity-ambient-settings-deadend
title: Fix the Ambient piece Settings button that appears to do nothing
status: open
priority: 1
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: []
added: 2026-12-13
---
In the Ambient workspace, Settings on a piece sets Selection::Source, but the right rail is locked to the room lamp inspector (inspectors.rs:37-45), so nothing seems to happen. Open an inline settings drawer, or switch to the source settings with a Back to Ambient button. Also: rename "Check lint" to "Check legibility" and drop the raw [CODE] prefixes; replace "3.4 missed bands" with plain advice; collapse the always-open Widget gallery by default; move Piece style / Backdrop / Sound into a per-piece Customize drawer.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
