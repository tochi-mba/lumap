---
id: ui-welcome-settings-golive-polish
title: Polish Welcome screen CTAs, scrollable Settings with path pickers, Go-Live FPS hints, and Setup cards
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/golive.rs, crates/lumap-app/src/editor/panels/looks.rs, crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: []
added: 2026-12-10
---
On Welcome (start.rs), show Continue editing <show> when returning from an open project, offer New blank show on single-display laptops plus a Rescan displays button, add Settings/Shortcuts links, style Try a look with theme::section_header, and support full list and removal on recent shows and room spots. Wrap Settings and Go-Live in ScrollArea so 720p screens never clip Close settings, add Browse pickers for ffmpeg path and Recordings folder, show N of M ready plus heaviest_sources inside Go-Live busy-FPS warning. In Setup (setup.rs), make entire projector cards clickable and wrap cramped Edge Blending and Calibration rows cleanly. Done when onboarding, settings, and go-live flows work cleanly at 1280x720.
