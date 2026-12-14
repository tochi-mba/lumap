---
id: widget-tiles-lit-share
title: Assert every library widget tile is lit
status: open
priority: 3
area: tests
files: [crates/lumap-app/src/editor/panels/steps/content_widgets.rs, crates/lumap-sources/src/showcase.rs]
depends: []
added: 2026-12-14
---
The four widgets that wait for something (notifications banner and glow, device status, now playing) are now drawn at work by lumap_sources::showcase::sample, tested lit > 0. Nothing asserts the share for all 16 WidgetPreset tiles. Add a test that builds each preset's preview frame the way content_widgets::preview_texture does (showcase sample, else open_source at t = 1.5) and asserts more than 5 percent of pixels are lit (showcase::lit_pixels); fix any tile that is not (an empty to-do list or message board may need sample items).
