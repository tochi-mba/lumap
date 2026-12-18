---
id: widget-the-door-vine
title: New widget: The door vine, one leaf for each day you kept a habit
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/widget/habit.rs, crates/lumap-vision/src/room_fx/vines.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: A vine climbs the real frame of your door, one leaf for each day you kept the habit.

The moment: You check in from the phone, and the bud at the tip opens while everyone is looking at
it.

How it works: It starts at the foot of the frame, goes up, over the top and down the other side;
the whole way round is a hundred check-ins. Each leaf is one day and stays where it grew, so the
same record always draws the same plant. A missed day leaves a short bare length of stem. It never
withers. Day 7, 30 and 100 are flowers. Second thing: the closed bud at the tip breathes until
today is done. Up to four habits or people climb together in their own colours. The leaves stir
lightly with the music. No people needed. No scan: it follows the outline of the door's surface.

What a guest sees: A glowing plant round the door, with a flower near the hinge that you look
oddly proud of.

Where the information comes from: The check-ins in the show file, made in the inspector, over OSC
or with `POST /api/widget/habit`, as the *Habit grid* does.

Private: What the habit is. No title on the wall unless you turn it on, and never the dates.

Missing or stale: With no check-ins there is one shoot at the floor. Two weeks without one and the
bud closes and goes dim; nothing falls and nothing scolds.

Settings: *Grows on* (a door or frame); *All the way round is* 30 to 365 days, default 100; *Show
the title*, default off; *Flowers at*, default 7, 30, 100.

Built from: `crates/lumap-sources/src/widget/habit.rs` (`days`, `streaks`), `checkins` in
`project/widget.rs`, the leaf and stem drawing in `crates/lumap-vision/src/room_fx/vines.rs`.

Hard part: The scan often finds a door frame as broken pieces. Use the outline of the door's own
surface as the path, which is always whole, and only lean on the scan to stay off clutter.

Done when: Adding one day changes only the tip in the picture; taking it back restores the picture
exactly; 100 check-ins with no gaps meet the foot on the other side.

Size: medium. Wow: 4

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-door-vine.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
