---
id: widget-the-neighbour
title: New widget: The neighbour, who fetches a broom when it is too loud too late
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-sources/src/pulse.rs, crates/lumap-sources/src/status/canvas.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: When the music is too loud too late, a window you had not noticed lights up on the wall and
the neighbour's silhouette walks up to the glass.

The moment: Arms folded. Then the broom comes out and thumps the ceiling. Turn it down and they
give a thumbs up and put the light out.

How it works: Sound over your limit in quiet hours, for longer than *Patience*, turns the window
on; staying loud brings the neighbour to the glass, then hands on hips, then the broom. Second
thing: the broom lands on the beat. They quite like the song. The window sits in a real frame or
door panel when the scan has one, otherwise it has its own drawn frame and sill. No people and no
scan needed. No music: the window is dark, so it is not there.

What a guest sees: A joke that needs no words, and that makes someone turn the music down.

Where the information comes from: The level and volume of what this computer plays, read from
Windows, plus the clock. No microphone is ever opened, so it hears the music, not the talking, and
the inspector says so.

Private: Nothing is recorded; one loudness number is kept for half a minute. Never on the wall:
the song.

Missing or stale: No sound reading means no window. It never scolds on a guess.

Settings: *Quiet from / until*, default 22:30 to 07:00; *Too loud* with a *Learn from now* button;
*Patience* 5 to 60 seconds, default 15; *Window size*.

Built from: `Volume` and `peak` in `crates/lumap-sources/src/live_input/now_playing.rs`,
`AudioPulse` in `crates/lumap-sources/src/pulse.rs`, polygons in
`crates/lumap-sources/src/status/canvas.rs`, a new `WidgetKind` in
`crates/lumap-core/src/project/widget.rs`.

Hard part: Windows may meter the sound before or after the volume knob. *Learn from now* sidesteps
it: the limit is whatever this room sounds like when you press it, stored as level and volume
together. Smooth over ten seconds so one loud chorus does not call them.

Done when: A fake level over the limit for 15 seconds at 23:00 lights the window and the same at
21:00 does not; the four poses can be told apart from across the room as plain silhouettes.

Size: small. Wow: 5

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-neighbour.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
