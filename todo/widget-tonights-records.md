---
id: widget-tonights-records
title: New widget: Tonight's records, every song played becomes a spine on the shelf
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: Every song you play tonight ends up as a record on your real shelf, a coloured spine among
the others, until by two in the morning the shelf is full of the evening.

The moment: Skip a song, and its record tips over and slides off the end of the shelf.

How it works: The song playing stands half pulled out, and light climbs its spine as it plays.
When it ends it is pushed in, the row leans over, and the next slides out. A spine is as wide as
the song is long (about 24 pixels for three minutes) and takes the cover's main colour. Second
thing: the row leans like real records until there are enough to hold each other up. The spines
hop slightly on the beat. A controller or the phone can walk along the row, and the one picked
shows its title large. No music: the shelf stays as it is. No people needed. No scan: the
surface's bottom edge.

What a guest sees: A record collection that grew while they were here, with their song in it.

Where the information comes from: Windows' media session, which lumap reads now: title, artist,
length and cover. The list is made by lumap as the night goes on; nothing from before lumap
started is known.

Private: What you listened to. A song played in a web browser is a plain grey spine with no title,
since that title can be anything. Titles show only for the song playing and one you pick. Never on
the wall: the app, or the cover itself. The list is forgotten when lumap closes unless you press
*Keep this night*.

Missing or stale: No media session (or not Windows): no new records, and the inspector says why. A
song with no length gets a standard spine.

Settings: *Record height* 100 to 240 pixels, default 160; *Show the playing title*, default on;
*Clear the shelf at* (an hour, default 12:00); *Include browsers*, default off.

Built from: `Track` in `live_input/now_playing.rs`, `TrackInfo` in `widget/live.rs`, the
main-colour finder `palette` and `gamut_clamp` in `live_input/notice_colour.rs`, `Rail`.

Hard part: Dark covers make spines nobody can see. Lift every colour to one lightness, as the
notification banner does for app colours, and let 6 pixels of wall between spines do the
separating. When the shelf is full, go to the next ledge, then close the oldest up.

Done when: A fake session of five songs with one skipped after twenty seconds leaves four spines
and one fall; a browser track's title is nowhere in the state or the frame.

Size: medium. Wow: 4

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do uses the real room (the shelf, `Rail`) but `depends` is empty: until that groundwork is done, only the no-scan version described above can be built. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Tonight's records** (the owner may rename) whose
  moving picture is a row of coloured record spines on a shelf, one half pulled out. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- It fills by itself from what plays (Windows' media session, the reader Now playing uses).
  Where that cannot be read, the tile is still there and the inspector says why: "lumap cannot
  see what is playing on this computer." docs/platforms.json gets its row.
- Walking the row: a controller's left and right, or two buttons on the phone remote (owner's
  and room roles). The picked record shows its title large (at least 90 projector px) for a
  few seconds.
- Private: titles show only for the song playing and the one picked; browser tracks are plain
  grey with no title unless **Include browsers** is ticked; the cover and the app are never on
  the wall.
- The list is forgotten when lumap closes unless **Keep this night** is pressed; it then says
  where it was saved. **Clear the shelf** is in the inspector: it asks once ("Clear tonight's
  records?") and is one undo step.
- **Clear the shelf at** is an hour of the day (default 12:00).
- No music: the shelf stays as it is. No scan: the surface's bottom edge.
- Safety: narrow spines lifted to one lightness with dark gaps; the hop on the beat is small,
  at most 3 a second; a skipped record tips and slides, no flash.

Done looks like, added: a UI test with a fake session reads four spines, presses *Clear the shelf* by name and
undoes it; a test in tests/remote/ walks the row from the phone; the tests above.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium, as marked.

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
