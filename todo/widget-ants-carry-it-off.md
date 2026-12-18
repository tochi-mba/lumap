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

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-ants-carry-it-off.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
