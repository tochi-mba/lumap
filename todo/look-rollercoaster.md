---
id: look-rollercoaster
title: New look: Rollercoaster, a little train rides the frame
status: open
priority: 3
area: library
files: [crates/lumap-core/src/autoshow/looks.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A little train climbs one side of the frame, hangs at the top corner, and drops down the
other.

The moment: The arms go up at the top. One hat comes off, floats down, and is caught on the next
lap.

How it works: The surface's own edge is the track. A chain pulls five cars slowly up the left,
they creep along the top, then fall down the right and race along the bottom until they brake. The
speed is worked out from height, so the fall feels like a fall. Wide shapes give a long race, tall
ones a long climb. With music the lap is a whole number of beats and the drop lands on one;
without it a lap takes 12 seconds.

Settings: cars (1 to 8, default 5, the dial); speed (0.5 to 2, default 1); track tint (default
warm bulbs); Move with the music (off).

Built from: the way `EdgeChase` measures round the border in `generator/looks.rs`; a table of
where the train is at each moment, worked out once per shape; the sum in `Ink::speed_at`
(`crates/lumap-core/src/autoshow/looks.rs`) to fit a lap to a song.

Hard part: corners. Round them, and turn each car by itself so the train bends. Cars must be about
5 % of the short side to survive a soft picture.

Done when: a test shows the train is fastest at the bottom right, never goes backwards and closes
its loop with no jump; a render shows it hanging at the top corner.

Cost: light. A thin band and five small shapes.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
