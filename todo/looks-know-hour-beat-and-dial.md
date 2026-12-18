---
id: looks-know-hour-beat-and-dial
title: Looks get the hour, a beat count, one dial of their own, and Start again
status: open
priority: 2
area: library
files: [crates/lumap-core/src/project/source_def.rs, crates/lumap-core/src/project/generators.rs, crates/lumap-core/src/project/params.rs, crates/lumap-session/src/pulse.rs]
depends: []
added: 2026-12-15
---

Groundwork that many of the new looks need.

Dial: a look has only speed, tint and Move with the music. Add one optional number, dial (0 to 1),
to SourceKind::Generator with a serde default (no schema bump) and the address /source/<id>/dial.
GeneratorKind::dial() gives its label, range and default for each kind, so the inspector says
"Seconds to burn" and never "dial". Two looks also need a short text.

Hour: looks know show time, not the time of day. Hand them seconds since midnight, the date, and
sunrise and sunset, the way set_audio_pulse hands them music. timepiece::wall_clock() and
lumap_core::sun have all of it, and LUMAP_CLOCK_TIME already holds the clock still for tests (a
held date has to be added).

Beat count: AudioPulse says that a beat hit, not which one. Add a running count where beat_at is
set in pulse.rs, so a look can alternate sides.

Start again: a generator has no playback, so it starts wherever show time happens to be. Looks
with a beginning need a Start again button that resets their phase.

Two drawing helpers: a layer worked out once per size and only compared with the clock each frame
(growth, webs and writing become nearly free; EmbeddedTex::still in generator/scenes.rs is the
pattern), and one helper that shades a shallow height map with a soft light from the upper left. A
few centimetres of drawn depth hold from every seat; deep holes do not.

Rules for every new look: about 0.5 ms a frame for a light one and never over 3 ms, because a room
may show twenty at once and they are drawn on the processor; nothing changes the speed while it
runs (a changed speed is a jump); right with no music and no scan.

Done when: the four values have addresses and tests, one existing look uses each, and the ignored
generator_costs test lists the new numbers.

Note (2026-12-15, games): The beat count is in: FrameSource::set_song_place(SongPlace { beats, bpm }) gives every source the beats since the song began, next to set_audio_pulse. Dial, hour and Start again are left.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-looks-know-hour-beat-and-dial.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
