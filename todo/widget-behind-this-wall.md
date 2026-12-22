---
id: widget-behind-this-wall
title: New widget: Behind this wall, the stars and planets that are really there now
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/paint/light.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: The wall turns to night glass, and the stars, planets and moon you see are the ones really
there, in that direction, right now.

The moment: "That one is Jupiter." Walk outside, look the same way, and it is.

How it works: You say which way the wall faces, once. The brightest stars appear as points,
planets as steady warm dots, and the moon at its true phase, moving as slowly as they do. Once a
minute one of them is named in large letters for six seconds. Second thing: when the moon is up,
the side of every real frame and shelf that faces it has a thin cold glint, and when it sets it
goes down behind the real shelf. By day a warm glow stands where the sun is. No people or music
needed. No scan: the sky without the glints. It is a map of that direction and not a true window,
since things line up exactly from one seat only, and the inspector says so.

What a guest sees: A few quiet stars, then a name they can check.

Where the information comes from: All worked out on the computer from the clock, the place set for
the Ambient scene, and the wall's direction. The stars are a short list lumap ships (the three
hundred brightest, numbers only, from the Bright Star Catalogue as NASA publishes it); the planets
come from published orbit formulas. No internet.

Private: Your place and which way your wall faces are never shown.

Missing or stale: No place set, no sky: a guess from the time zone would be wrong, and a wrong sky
is worse than none. The inspector asks for it.

Settings: *This wall faces* (compass, or "the sun sets behind it"); *How much sky* 40 to 120
degrees, default 70; *Say the names*, default on; *Faintest star* magnitude 1 to 4, default 3.

Built from: `sun.rs` and `SunLocation`, `moon_phase` in `widget/kinds.rs`, `edge_dt` and
`edge_grad` in `room_fields/mod.rs` for the glints, the glow drawing in
`crates/lumap-vision/src/paint/light.rs`.

Hard part: A faint star is one dim pixel on a cheap projector. Show brightness by size (4 to 14
pixels), all at full light, and no more than about forty points at once. Confirm the star list's
licence before shipping it.

Done when: Tests place Sirius, Jupiter and the Moon for three known dates and places to within two
degrees; the owner finds the named planet outside.

Size: medium. Wow: 4

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do uses the real room (the glints on real frames and the moon setting behind the shelf) but `depends` is empty: until that groundwork is done, only the no-scan version described above can be built. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Behind this wall** (the owner may rename) whose
  moving picture is a few stars, one with a name beside it, and a thin moon. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **This wall faces** is asked once, in a way nobody needs a compass for: eight plain choices
  (North, North-east, ...) with *I do not know* opening two helpers: "the sun sets behind this
  wall" or "the sun rises behind it". The expert can type degrees.
- No place set: nothing is drawn and the inspector says "Tell lumap where you live to see your
  real sky. Set your place in Ambient." with the button. Never a guessed sky.
- The inspector says once, plainly: "This is a map of what is behind the wall. It lines up
  exactly from one seat only."
- A name is on the wall for six seconds once a minute, at least 90 projector px tall. *Say the
  names* turns that off.
- Daytime: a warm glow where the sun is; the inspector says "The stars are out after sunset
  (18:42 today)".
- Safety: up to forty points on a dark wall, no flashing, nothing brighter than a star's dot;
  it is the darkest widget there is, so check it does not look "off": the first star appears
  within two seconds.
- Before shipping: the star list's licence must be confirmed by the owner (the text above says
  so); add its credit to the app's licences page.
- Phone remote: nothing.

Done looks like, added: a UI test sets *This wall faces* by keyboard and reads the no-place sentence; the three
sky tests above; a render test that with no place nothing is drawn.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium. Split when taken: (1) the sky without the room (stars, planets, moon,
names). (2) the glints and the moon setting behind the real shelf, after the groundwork.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-behind-this-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
