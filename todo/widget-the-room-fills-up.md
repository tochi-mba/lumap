---
id: widget-the-room-fills-up
title: New widget: The room fills up, a timer as a waterline with a paper boat
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: A timer as water: the level rises up the wall from the floor, past the shelf and the light
switch, and when it reaches the top, someone pulls the plug.

The moment: The last minute, when the waterline is at the ceiling. Then a whirlpool opens at the
door handle and the whole room drains in six seconds.

How it works: Only the surface of the water is lit: a moving line 8 pixels thick, a short shimmer
below it and a few bubbles, so the wall stays dark. The water's height is the share of the time
gone. It slaps and splashes as it passes each real ledge, and frames let go a string of bubbles as
they go under. A paper boat rides the surface with the minutes left on its sail. Second thing: the
boat bumps along under the shelf until the water lifts it round the end and on top. Music makes
the surface choppier. A person's shadow pushes waves with the live camera on. No scan: a level
line with the boat, and nothing to bump into.

What a guest sees: The room is flooding, slowly, and everyone starts watching the line.

Where the information comes from: The minutes you set and the computer's clock. Nothing else.

Private: Nothing, unless you type a label.

Missing or stale: After the drain the boat stays stranded on its side on the top shelf with "+3
MIN" counting up, so a timer missed is still seen. Keep the end time in the show file, so a
restart of lumap comes back to the right level.

Settings: *Minutes* 1 to 90, default 10; *Start*, *Pause*, *Reset* (the addresses the timer has
now); *Plug* (a pin, default "door handle"); *Number on the sail*, default on.

Built from: `pomodoro` in `widget/kinds.rs` and the timer clock in `widget/source.rs`; waves from
`crates/lumap-vision/src/room_fx/ripples.rs`; droplets from `waterfall.rs`; `steps_proj` in
`room_fields/mod.rs`.

Hard part: One long line breaks where a doorway steps back. Do not try to hide it: end the line in
a little foam on each side of every depth step, so it looks like water meeting an edge.

Done when: At half time the line is at half height to within 2 % in the render; the boat's path
never crosses a ledge in a test; the boat's number reads from 4 m.

Size: medium. Wow: 5

Note (2026-12-15, angry-hermann): The waterline over real depth exists: water_level_mask in crates/lumap-vision/src/depth.rs, tested and not used, reading ScanData::room3d(). The first camera's up is not the room's: take the floor plane, or let the person level it once. Test that water covers the low parts first, and that an unknown depth falls back to the level line.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-room-fills-up.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
