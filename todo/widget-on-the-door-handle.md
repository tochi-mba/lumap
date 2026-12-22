---
id: widget-on-the-door-handle
title: New widget: On the door handle, what to take today hangs from the real handle
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: What you need to take today is hanging on your real door handle: an umbrella, a scarf, a
sun hat, drawn in light.

The moment: Someone reaches for the umbrella.

How it works: Up to three things hang from the handle, each at least 250 pixels tall, drawn as
flat bold shapes. An umbrella for likely rain, a coat and scarf under 5 degrees, a jacket under
14, a hat and dark glasses for strong sun. They swing by the real wind. Second thing: if it is
raining now, the umbrella drips on to the nearest ledge below. Nothing needed means an empty
hanger. No music or people needed. No scan: only the pin.

What a guest sees: An umbrella on your door that is not there, and they know what it means without
asking.

Where the information comes from: Open-Meteo, hourly `apparent_temperature`,
`precipitation_probability`, `uv_index` and `wind_speed_10m`, for the hours you choose. Or a typed
line: `coat, umbrella`.

Private: The town, never shown.

Missing or stale: A forecast older than six hours takes everything away, hanger too, so nothing on
the handle means "not known" and an empty hanger means "nothing needed".

Settings: *Hangs on* (a pin); *For* the next 12 hours or tomorrow, default next 12 hours; *I feel
the cold* -5 to +5 degrees, default 0; *Weather place*.

Built from: `widget/weather.rs`, `status/canvas.rs`, `Pin`, `WidgetKind`.

Hard part: Light cannot draw a dark coat. Draw everything in pale warm colours with a brighter 4
pixel outline, and tell things apart by shape alone, checked as silhouettes.

Done when: A table of twelve forecasts gives the expected things in a test; five people name each
shape from 4 m.

Size: small. Wow: 4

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
- Where: Design, Library, *Widgets*, a tile named **On the door handle** (the owner may rename) whose
  moving picture is an umbrella hanging from a door handle. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **Hangs on** lists pins by name. No pin: "Pin your door handle in Map (Tools, Pin a point) to
  hang things on it." and until then it hangs from the top middle of the surface.
- Weather is off until the widget's own box is ticked (*Allow internet fetch (opt-in)*, the
  existing words). Unticked, the typed line works (`coat, umbrella`) and the inspector shows
  the words it understands: umbrella, coat, scarf, jacket, hat, glasses.
- The inspector says why each thing hangs there, in words: "Umbrella: 70 % chance of rain this
  afternoon." "Scarf: it will feel like 2 degrees." Degrees follow the computer's own units.
- Nothing on the handle means "not known"; an empty hanger means "nothing needed". Say this
  once in the inspector, since on the wall the difference is small.
- A wrong forecast is the likely complaint: the inspector shows when it was fetched ("Forecast
  from 14:10") and the credit "Weather data by Open-Meteo".
- Safety: pale warm shapes with a brighter outline, swinging slowly; nothing flashes.
- Phone remote: nothing.

Done looks like, added: a UI test types `coat, umbrella` and finds both shapes in the render; a test that with the
box unticked nothing is fetched; the twelve-forecast table above.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: small, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
