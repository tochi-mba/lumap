---
id: look-the-lift
title: New look: The lift, a door that opens on somewhere else every time
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The door is a lift: light slides down the crack as the cabin passes, a needle swings over
the top, and the doors part on somewhere else every time.

The moment: Once in a while they open on somebody already standing there. He looks at you, presses
the button again, and the doors close.

How it works: Two brushed-metal halves meet at a thin crack. A half-moon dial of lamps fills the
top seventh. Every 30 to 60 seconds a line of light runs down the crack, the needle settles, and
the halves slide apart for 12 seconds on one of the existing tall scenes (underwater hall, paper
forest, rainy alley, space station), already drawn in a door's shape. About one stop in nine is
the stranger, a plain shape with a hat. With music the doors open on a beat; without it they keep
their own time. A wide surface gets a goods lift whose shutter rises.

Settings: seconds between stops (15 to 120, default 45, the dial); speed (0.5 to 2, default 1);
metal tint (default warm steel); Move with the music (off).

Built from: `render_sized` in `generator/mod.rs` for the floors, `scenes_odyssey.rs` and
`scenes.rs` for the pictures, `come_and_go` in `scenes.rs` for the fades.

Hard part: a deep picture behind the doors slides against the frame as people walk. Keep each stop
short and pull the doors shut before anyone studies it. The metal needs a broad matte sheen: a
sharp highlight is right from one seat only.

Done when: a test shows the halves meet with no gap when closed and every floor comes up within
one round; three renders show closed, half open and open.

Cost: light while closed. While open, the one scene behind plus a copy, so medium: draw that scene
at its own size, where its picture is already cached. Give each lift its own starting moment so
twenty never open together.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
