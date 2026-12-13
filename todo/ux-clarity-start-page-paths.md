---
id: ux-clarity-start-page-paths
title: Start page: remove duplicate buttons and offer three clear paths
status: open
priority: 2
area: shell
files: [crates/lumap-app/src/editor/panels/start.rs]
depends: []
added: 2026-12-13
---
start.rs shows "Start from the demo" and "1-Projector Demo" (141-144), "New Empty Room" and "Rescan displays" twice each (193-215), then quick actions "Play Room Breaker" / "Set up Ambient room" / "Snow on wall" / "Scan my room". Reorganise into three labelled paths: Try it (demo, no projector needed: opens the Wall Sim preview), Set up my room (detect projector -> scan -> pick an effect, with a progress indicator), Open a show. Show detected displays once, with a single Rescan. Every quick action should say what it needs first (e.g. "Snow on wall - needs a scan; we will scan first").

Source: UI/UX clarity audit 2026-12-13 (scan/setup and show/live panels, user screenshots).
