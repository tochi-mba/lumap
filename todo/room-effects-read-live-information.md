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
letters. Words and numbers go on a normal widget surface placed by suggest_text_bands, at least 90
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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
