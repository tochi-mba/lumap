---
id: window-light-step-two
title: Window light: light from another town, with its weather, a cat on the sill and a car on the beat
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/generator/window.rs, crates/lumap-core/src/sun.rs, crates/lumap-sources/src/widget/weather.rs]
depends: []
added: 2026-12-20
---
The second half of look-window-light. The look Window light now draws the slanted patch, leaf shadows, the hour's colour, street light and a passing car, by the show's hour or a held Time of day. Still to build, in this order: (1) the sun's true height and direction for an hour in lumap-core sun.rs (it has only sunrise and sunset, so Window light and Sun shafts fake the path from that fraction); (2) Light from: a typed latitude, longitude and UTC offset, offline, coordinates rounded to one decimal, the local time lettered on a pane and the town's name only with Show the name; (3) weather through the widget's reader only when its internet box is ticked: cloud softens the bars, wind stirs the leaves, rain streaks the panes, moonlight strength, and a reading older than 3 h falls back to a clear sky with still leaves; (4) six panes, Whoever has the sun, the cat on the sill and the bird on the bar; (5) a car that passes on a beat, which needs a small per-source event latch fed by the song's beats since a look is drawn from one instant; (6) the patch stepping where it crosses a nearer thing, from the scan. Also wanted: lumap render --hour HH:MM so docs and try-outs can picture any hour, and one shared set of picture-measuring test helpers for the generator tests.

## Docs & ADRs to update

- docs/design/library.md, docs/design/looks.md, docs/design/widgets.md, docs/reference/cli.md for the render flag; CHANGELOG.md.
