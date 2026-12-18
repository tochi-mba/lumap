---
id: look-colours-you-made-up
title: New look: Colours you made up, a grey picture turns to full colour that is not there
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: Stare at a dot for twenty seconds, and a black and white picture turns to full colour that
is not there.

The moment: Everyone says "it's in colour", then someone moves their eyes and it drains to grey.

How it works: A picture is shown for 20 seconds in strong opposite colours at even brightness,
with a dot to stare at. Then, in one cut, the same picture in greys. Tired eyes supply the true
colours for several seconds. Everyone in the room gets it at the same time, wherever they sit. Ten
seconds of rest, then the next of four pictures. It needs no music, and ignores it.

Settings: staring time (12 to 30 s, default 20, the dial); colour strength (through the tint,
default full).

Built from: four pictures drawn from simple shapes (balloons, poppies, beach huts, fruit) split
into brightness and colour, the cross of `LilacChaser` in `generator/illusions.rs` for the dot.

Hard part: the two pictures must have their outlines in exactly the same place, and nearly even
brightness in the first. The projector's own colours decide how well it works, so tune the
strength on the wall. The blurb must tell people to stare. The cut is meant to be a jump, so
`no_look_jumps_where_its_loop_comes_round` has to skip this one, as it skips the strobe.

Done when: a test shows the grey picture has no colour at all, red, green and blue equal at every
pixel; three people who have not seen it say what colour the poppies are.

Cost: light. Two still pictures; a new frame only at a change.

Size: small. Wow: 5.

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
