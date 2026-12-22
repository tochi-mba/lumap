---
id: widget-rain-on-the-shelf
title: New widget: Rain on the shelf, the real shelf is the next twelve hours
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-vision/src/physics/snow.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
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

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do waits for it. It also reads the weather, which waits for the owner's answer in `weather-source-licence` (blocked). UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Rain on the shelf** (the owner may rename) whose
  moving picture is drops falling on part of a shelf and a small pool. It belongs in whichever group `widgets-are-easy-to-find-and-set`
  makes. One click puts it on the selected surface; with none selected the tile says "Pick a
  surface first". Press the tile on a second surface and it is a second one with its own
  settings.
- Settings are in the inspector under the names given above, each with an accessible name
  (`labelled_by` for fields and sliders) and a default that works with nothing typed. Each gets
  a parameter address so OSC, MIDI, cues and undo work.
- It fades in when put on and fades out when taken off. With reduce motion on (Settings) it
  keeps its meaning and drops the lively parts. A live show and Blackout treat it as any
  content; nothing of the editor reaches the projector.
- Instructions and errors are said in the inspector, never drawn on the wall: guests read the
  wall.
- Guide: docs/design/room-widgets.md (and docs/design/widgets.md); its name in docs/terms.json;
  CHANGELOG under Added.
- Weather is off until the widget's own box is ticked (*Allow internet fetch (opt-in)*). Until
  then the typed line works (`rain 15-18, snow 20-22`) and the inspector says "Tick the box for
  the real forecast, or type the hours yourself."
- **Weather place** is typed as a town; a town that is not found says "No place called that.
  Check the spelling or add the country." It is never drawn unless *Show place* is ticked.
- The meaning has to be learnt once ("left is now, right is tonight"). *Say it in words* puts
  "RAIN IN 3 H" at least 90 projector px tall; the inspector suggests it the first time.
- Black means unknown and a thin warm line means dry: the inspector shows that key in words,
  and the time of the forecast ("Forecast from 14:10") with the credit "Weather data by
  Open-Meteo".
- No scan: the surface's bottom edge is the shelf, and the inspector says "Scan the room and
  it will rain on your real shelf."
- With music on a beat ripples the pool, at most 3 a second. With the live camera on a shadow
  splashes; with it off nothing is said.
- Safety: thin drops and a low pool on a dark wall; the spill at the left end is water moving,
  not a flash; nothing fills the surface.
- Phone remote: nothing.

Done looks like, added: a UI test types `rain 15-18` and reads the forecast line; a test that with the box
unticked nothing is fetched; the three render tests above.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-widget-rain-on-the-shelf.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D11 (the weather source: Open-Meteo is non-commercial; it must be free for this use with at most a credit line; weather-source-licence holds the question).
