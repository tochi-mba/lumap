---
id: ambient-doc-labels-and-weather-privacy
title: docs/ambient.md disagrees with the code on style packs, labels and what the weather widget sends
status: open
priority: 2
area: ambient
files: [docs/ambient.md, crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs, crates/lumap-sources/src/widget/weather.rs]
depends: []
added: 2026-12-14
---
Found while syncing the docs (docs/widgets.md is now right). docs/ambient.md: (1) says a style pack recolours every ambient piece; packs restyle clocks, both notification panels, device status, now playing without album art and every widget but the photo frame, wherever they are shown, and leave looks and media alone (ambient_post.rs, live.rs scene pack on the whole SourceSet). (2) label drift: 'Digital' is 'Digits', 'Oscilloscope trace' is 'Oscilloscope ribbon', 'Box (4-4-4-4)' is 'Box 4-4-4-4', 'Coherent' is 'Coherent 5.5-5.5', 'Allow internet fetch' is 'Allow internet fetch (opt-in)', and 'Now playing, atelier (or minimal, neon, retro) in Step 3's Widgets library' names Ambient-menu entries; the Library has one 'Now playing' tile. (3) privacy: it says only the place's name is sent; weather.rs sends the place name to geocoding-api.open-meteo.com, then the returned latitude and longitude (3 decimals) to api.open-meteo.com. The inspector hover text (ambient_widget_inspector.rs, near the 'Allow internet fetch (opt-in)' checkbox) and the weather.rs module comment make the same wrong claim. Done: ambient.md, the hover text and the comment say exactly what is sent; labels match the code.
