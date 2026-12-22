---
id: widget-ants-carry-it-off
title: New widget: Ants carry it off, tick a to-do and ants take the words away
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/kinds.rs, crates/lumap-control/src/web/widget_routes.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: Your to-do list is written on the wall, and when you tick something off, a line of small
glowing ants files out of the light switch, picks the words up letter by letter and carries them
home along the door frame.

The moment: "LAUNDRY" walks away. Two ants struggle with the L, drop it on the shelf, and one
comes back for it.

How it works: Up to five open items stand in large letters. When an item becomes ticked, each
letter turns into its own small body, two or three ants take it, and they walk to the nearest real
edge, then along the room's edges to the light switch, where they go in one at a time. The route
is the cheapest path over the scan's distance-to-edge field, so it hugs frames and shelves and
goes round clutter. Second thing you notice: there are always a few scouts out on the edges, one
for each thing still to do. An empty list leaves one ant asleep by the switch. With the live
camera on, ants stop and go round the shadow of a hand. Music does nothing here. No scan: they
walk down to and along the surface's own edge. No switch pin: they vanish at the foot of the
nearest upright edge.

What a guest sees: Ants stealing words. Nobody needs to know it is a list.

Where the information comes from: The text file chosen in *Local folder / file* (read again within
about two seconds of a change) or the typed lines, as `[ ]` and `[x]`. Ticks come from editing the
file, the inspector, or a new tick list on the phone remote over the home network. Microsoft To Do
and Google Tasks are not read: they need an account.

Private: Anyone in the room can read the list, so a line starting with `#` is never drawn and
*First word only* is offered. Never on the wall: the file's name or folder, or finished items
after they are carried off.

Missing or stale: A file that cannot be read keeps the last list for an hour while one ant walks
about holding a question mark; then the words go and the inspector says which file is missing.

Settings: *Ant home* (a pin, default "light switch"); *Ants* 10 to 80, default 30; *Items shown* 1
to 5, default 3; *First word only*, default off.

Built from: `todo_items` in `crates/lumap-sources/src/widget/kinds.rs`, `text_file` in
`widget/files.rs`, `layout.rs` for fitting; `RoomFields::nearest_edge`, `edge_dt` and
`clutter_keep` in `crates/lumap-vision/src/room_fields/`; a new `room_fx/ants.rs`; a route beside
`habit` in `crates/lumap-control/src/web/widget_routes.rs`.

Hard part: Small legs turn to mush. Draw an ant as three soft dots 24 to 30 projector pixels long
and let the walk (a wiggle, a queue, a pause to touch noses) say "ant". Work the route out once
per tick on a coarse grid, never per frame.

Done when: A test ticks one of three items and every letter of that item, and no other, ends at
the pin within 25 seconds; the route is never inside clutter; on the wall people laugh without
being told what it is.

Size: large. Wow: 5

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do waits for it. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Ants carry it off** (the owner may rename) whose
  moving picture is a word being carried away letter by letter along a door frame. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- The list comes from the file or the typed lines the To-do widget already reads. A tick is made
  in the inspector (a tick box per line, named by its text), by editing the file, or on the
  phone remote: a new list there with a large tick box per item, for the owner's and room
  roles, not for guest links. `widgets-are-easy-to-find-and-set` also wants ticks in the
  inspector: build the tick once and use it in both.
- A tick made by mistake: untick within the walk and the ants bring the word back; after it,
  the item returns as a new line. A tick is one undo step in the editor.
- **Ant home** lists pins by name. No pin called "light switch": "Pin your light switch in Map
  to give the ants a home. Until then they leave at the nearest upright edge."
- A line starting with `#` is never drawn; say so under the list: "Start a line with # to keep
  it off the wall." *First word only* is a tick box with that name.
- A file that cannot be read: the inspector names the file and offers *Choose another*; the
  wall keeps the last list for an hour, as said above, and never shows a path.
- With the live camera on, ants walk round a hand's shadow; with it off nothing is said.
- Safety: small soft dots moving slowly on a dark wall; letters under full white; no flashing.

Done looks like, added: a UI test ticks an item by its name in the inspector and a test in tests/remote/ ticks one
from the phone; a guest link is refused; a render test that a `#` line and the file's name are in
no frame.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Split when taken (it is marked large):
1. The tick: in the inspector and on the phone, with the route beside `habit`.
2. Ants that carry one ticked item's letters to the foot of the surface, with no scan.
3. The route along the room's real edges to a pin, the scouts and the sleeping ant.
4. Ants that go round a hand's shadow.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-ants-carry-it-off.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
