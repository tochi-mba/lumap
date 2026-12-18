---
id: widget-the-egg
title: New widget: The egg, it hatches on the date
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: An egg sits on your real shelf with one spot for each day left, and on the date it hatches
and shows what is inside.

The moment: It moves. Someone saw it move. Days later there is light in the cracks.

How it works: The spots are the days left, so one goes each morning; above thirty, each spot is a
week. It rocks every few minutes at first and more as the day comes nearer. In the last week
cracks of light open, and in the last ten seconds the numbers glow through the shell. Then it
opens, the pieces fall and bounce off the real shelf, and your words or picture stand in the
light, as large as the surface allows. Second thing: a hand held near it makes it glow and beat
faster (live camera on). Music does nothing. No scan: it sits on the surface's bottom edge.

What a guest sees: An egg, and the only question anyone asks is what is in it.

Where the information comes from: The date and the words or picture you choose, and the computer's
clock.

Private: The inside is the point. It is never shown early, and the phone remote and the assistant
are told only "sealed".

Missing or stale: A date it cannot read gives an egg with no spots that never moves, and the
inspector says *Set a date as YYYY-MM-DD*. If lumap was off at the moment, it hatches the first
time it is shown in the day after. Afterwards the open shell stays until midnight.

Settings: *Hatches on* (date and time); *Inside* (words or a picture); *Size* 150 to 500 pixels,
default 260; *Answers to a hand*, default off.

Built from: `countdown` in `widget/kinds.rs`, `photo` in `widget/files.rs`, the bouncing in
`physics/balls.rs`, `Rail` for the seat.

Hard part: Thirty spots on a small egg are a blur. Under ten days draw large single spots of 14
pixels or more; above that draw them in rows of five and write the number under the egg for a
moment each hour.

Done when: Tests check the spots for 1, 10, 30 and 31 days; before the moment, no frame and no
reported state changes with what is inside; a render shows it sealed, cracked and open.

Size: small. Wow: 4

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
