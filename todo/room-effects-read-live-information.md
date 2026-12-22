---
id: room-effects-read-live-information
title: Room effects can read the weather, the calendar and the timer
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-vision/src/room_fields/mod.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---
Groundwork for widgets that use the real room. Today's widgets (SourceKind::Widget) never see the
scan, and the room effects (SourceKind::Room) never see the weather, the calendar or the timer.

Do: one small RoomInfo value (hours of weather, events, minutes left, ticked items), worked out by
the existing readers in crates/lumap-sources/src/widget/, carried to the room thread in Inputs
beside RoomFields. The drawing then lives in crates/lumap-vision/src/room_fx/, as the waterfall
does.

Words are a separate layer: room effects draw at a third of the projector's size, too soft for
letters. Words and numbers go on a normal widget surface placed by the text bands (`text_bands::find`, or
`text_bands::on_surface` for one surface, in `crates/lumap-session/src/scan/text_bands.rs`), at least 90
projector px tall.

Real things by name: "the light switch" and "the door handle" are pins the user can already set
(Pin a point in Map). "The shelf" is the longest level ledge. With no scan, the shelf is the
bottom edge of the surface the widget is on.

Weather stays Open-Meteo, off until Allow internet fetch is ticked, at most every half hour. Its
free service is for non-commercial use and its data is CC BY 4.0: add the line "Weather data by
Open-Meteo" to the inspector, and ask the owner whether lumap's use of it is allowed (a paid plan
or another source if not).

Old information never passes for new: when a reading goes stale, the thing on the wall stops or
leaves in a way each widget names.

Done when: a test effect draws from a made-up RoomInfo, a stale one is marked stale, and nothing
is fetched while the box is not ticked.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): what a room effect is handed is `Inputs` in
`crates/lumap-session/src/room.rs` (58); the scan's fields are
`crates/lumap-vision/src/room_fields/mod.rs`; the readers are in
`crates/lumap-sources/src/widget/` (`weather.rs`, `agenda.rs`, `productivity.rs`,
`forecasts.rs` and others); the consent is the checkbox "Allow internet fetch (opt-in)" in
`crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs` (264), whose hover
names the Open-Meteo service. `RoomInfo` does not exist yet (grep finds none).
The text bands are in `crates/lumap-session/src/scan/text_bands.rs` and `text_bands/`.

UI/UX: this is groundwork, so by itself a person sees one thing only: the line "Weather data
by Open-Meteo" in the inspector of anything that shows weather. But it sets rules that every
later effect's UI depends on, so pin them here:
- Nothing is fetched until "Allow internet fetch (opt-in)" is ticked. A room effect that
  wants weather with the box unticked shows, on its panel: "This uses the weather. Tick Allow
  internet fetch on the weather widget to let it." and runs its plain version meanwhile.
- Stale information never passes for new. Each kind of reading has an age after which it is
  stale (say them in the code: weather 2 hours, a timer at once); `RoomInfo` carries the age,
  and the effect's panel says "Weather from 14:10" when it is old.
- Words and numbers never go through a room effect (too soft at a third of the size): they
  go on a normal widget surface at least 90 projector px tall. An effect that needs words
  places such a surface and says where.
- "The shelf", "the light switch" and "the door handle" are named in the UI as the person
  named them (pins), or as "the longest shelf" when lumap picked it.
- Calendar events and to-do items are private: an effect that draws from them must not put
  their text on the wall unless the person chose that, and `RoomInfo` should carry counts and
  times by default, text only when asked.
- No show-time risk: readers run off the frame and room threads, as they do today.

Owner's decision inside this task: whether lumap's use of Open-Meteo's free service is
allowed (it is for non-commercial use). Ask before building on it; the fallback is a paid plan
or another source.

Done looks like: the task's three checks as tests (a test effect draws from a made-up
`RoomInfo`; a stale one is marked stale; nothing is fetched while the box is unticked: assert
on the fake fetcher's call count), plus a UI test that the Open-Meteo line is in the weather
inspector. Guide: `docs/design/widgets.md`, `docs/design/room-effects.md`; CHANGELOG line.

Size: one change (the value, its carrying, one test effect, the credit line).

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-effects-read-live-information.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D11 (the weather source: Open-Meteo is non-commercial; it must be free for this use with at most a credit line; weather-source-licence holds the question).
