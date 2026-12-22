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

Where it lives (checked 2026-12-22): the look is drawn in
crates/lumap-sources/src/generator/window.rs (it reads the show's hour, `ShowHour`, from
generator/helpers.rs); its name "Window light" is in crates/lumap-core/src/looks.rs and
crates/lumap-core/src/project/generators.rs; the sun is crates/lumap-core/src/sun.rs
(`sun_times`, `day_parts_for_sun`: sunrise and sunset only); the weather reader is
crates/lumap-sources/src/widget/weather.rs; the CLI is crates/lumap-app/src/cli.rs
(`lumap render`, whose flags are in docs/reference/cli.md; a clock can already be held with
`LUMAP_CLOCK_TIME`). `look-window-light` is no longer on the list (its first half is done).

What it looks like on a real bedroom wall: a slanted patch of light as if a window were behind
you, with the bars of its frame and leaf shadows, in the colour of the hour, in a town you
choose. It fades in and out with the look; nothing in it flashes; the brightest part stays under
full white. Music: only the car on a beat (part 5). People: nothing.

UI/UX:
- Where: Design, Library, *Looks*, the tile *Window light*; its settings are in the inspector.
- **Light from**: three fields, *Latitude*, *Longitude*, *Hours from UTC*, each a labelled drag
  value, with the plain help "Find them on any map. One decimal is enough." A wrong value is
  said beside the field ("Latitude is between -90 and 90"). The town's name is typed by the
  person and shown on the wall only with **Show the name** ticked. Coordinates are rounded to
  one decimal in the file and never drawn.
- **Weather**: uses the widget's own consent box, with the same words (*Allow internet fetch
  (opt-in)*); unticked, the look is a clear sky and says so in the inspector: "Clear sky. Tick
  the box to use real weather." A reading older than 3 h: clear sky, still leaves, and the
  inspector says "Weather not updated since 14:10". The weather source is the subject of
  `weather-source-licence`, which is blocked on the owner: part 3 waits for it.
- **Whoever has the sun**, the cat and the bird are tick boxes with those names.
- All settings get parameter addresses, so OSC, MIDI, cues and undo work.
- `lumap render --hour HH:MM` is the expert's path; a wrong hour is refused with the usage line.
- A live show and blackout as any look. Accessible names on every field. Phone remote: nothing
  new.
- Guide and CHANGELOG as listed below.

Done looks like, per part: (1) a unit test of the sun's height and direction for three known
dates and places within 1 degree; (2) a render test that the patch moves between two hours at a
typed place, and that no coordinate is in the picture; (3) a test with a fake reading for cloud,
wind and rain, and a stale one; (4) a render per choice; (5) a test that the car passes on a
beat of a fake song and not otherwise; (6) a test on a synthetic scan that the patch steps at a
nearer thing; a CLI test of `lumap render --hour 07:30`. Frame time at 1920x1080 measured after
each part, 8 ms the target.

Split when taken (one change each, in this order): 1. the sun's true path in sun.rs.
2. *Light from* and `lumap render --hour`. 3. weather (blocked, see above). 4. the six panes,
the cat and the bird. 5. the car on a beat (the event latch). 6. the patch stepping over nearer
things. The shared picture-measuring test helpers go in with part 1.

## Docs & ADRs to update

- docs/design/library.md, docs/design/looks.md, docs/design/widgets.md, docs/reference/cli.md for the render flag; CHANGELOG.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D11 (the weather source: Open-Meteo is non-commercial; it must be free for this use with at most a credit line; weather-source-licence holds the question).
