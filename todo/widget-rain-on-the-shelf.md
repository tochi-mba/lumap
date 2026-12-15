---
id: widget-rain-on-the-shelf
title: New widget: Rain on the shelf, the real shelf is the next twelve hours
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-vision/src/physics/snow.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information, ledges-that-lean]
added: 2026-12-15
---
Pitch: A real shelf becomes the next twelve hours, left end now and right end later, and where
rain is coming, drops fall on that stretch of the shelf and gather in a pool.

The moment: The pool creeps towards the left end all afternoon. When it gets there it pours off
the end of the shelf, and it is raining outside.

How it works: Each twelfth of the shelf is an hour. Rain falls only over the hours that expect it,
harder for more millimetres, and the pool's depth is the hour's rain. Snow hours pile up instead.
Dry hours we know about get a thin warm line along the ledge. Everything slides left as time
passes. Second thing: the drops lean, by the real wind. A second ledge below catches the overflow.
With music on, a beat sends a ripple through the pool. With the live camera on, a shadow under the
fall splashes. No people and no music: it just rains. No scan: the surface's bottom edge is the
shelf.

What a guest sees: Water lying on a shelf that is not wet. Tell them "left is now, right is
tonight" and they check it against their phone.

Where the information comes from: Open-Meteo, hourly `precipitation`, `precipitation_probability`,
`snowfall`, `wind_speed_10m` and `cloud_cover` for the typed place. Without the internet, a typed
line such as `rain 15-18, snow 20-22`.

Private: The town. It is not written on the wall unless *Show place* is on, and coordinates never
are.

Missing or stale: A forecast already holds its hours, so if fetching stops the shelf keeps sliding
and the hours nobody knows about stay black. Black means unknown, the warm line means dry, so the
two are never mixed up. After twelve hours without an answer the shelf is empty.

Settings: *Hours on the shelf* 6 to 24, default 12; *Rain chance to show* 20 to 90 %, default 50;
*Weather place*; *Say it in words* ("RAIN IN 3 H"), default off.

Built from: `forecast_url`, `parse_forecast` and `WeatherFeed` in
`crates/lumap-sources/src/widget/weather.rs`; the ledge pools and spill in
`crates/lumap-vision/src/room_fx/waterfall.rs`; settling snow in
`crates/lumap-vision/src/physics/snow.rs`; `Rail` in `room_fields/anchors.rs`.

Hard part: The existing pool evens its water out along the whole shelf, which would wipe out the
hours. Give each wet run its own ends and let water move only inside it; only the run touching the
left end may spill. A forecast can also be wrong by an hour: say so in the inspector.

Done when: With a fixed forecast of rain from hour 3 to 5, every drop lands between 25 and 42 %
along the rail; three simulated hours later `spilled()` starts to count; known dry hours and
unknown hours differ in the render.

Size: medium. Wow: 5
