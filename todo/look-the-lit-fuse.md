---
id: look-the-lit-fuse
title: New look: The lit fuse, it fizzes round the frame and ends in a bang or a flag
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A fuse fizzes all the way round the frame, and everyone watches to see what happens at the
end.

The moment: Sometimes a burst of sparks fills the door. Sometimes there is a small puff, and a
little flag drops down that says BANG.

How it works: A cord runs round the surface's edge. A spark eats along it, spitting embers,
leaving a dull red glow that cools behind. On the last side it slows down, stops, seems to go out,
and then goes. Three endings take turns: the burst, the flag, and the fuse running in to light a
candle in the middle. With music the sparks jump on each beat. In silence it just burns.

Settings: seconds to burn (10 to 600, default 45, the dial); spark tint (default orange white);
Move with the music (on).

Built from: the border measure of `EdgeChase`, `spark` in `hearth.rs`, `blackbody` and the candle
in `nature.rs`, the restart part.

Hard part: a look joins show time in the middle, so without a restart the fuse starts half burnt.
*Start again* and a cue address come with it, or it is not worth shipping. The burst swells over a
quarter of a second: never a flash.

Done when: a test shows the spark reaches the end exactly at the set time after a restart, and the
burst never brightens the whole picture in one step; renders of the three endings.

Cost: light. A band, forty sparks, and one burst a lap.

Size: small. Wow: 4.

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
