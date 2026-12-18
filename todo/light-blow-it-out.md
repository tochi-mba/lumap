---
id: light-blow-it-out
title: Light: Blow It Out, a real candle with a flame of light
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/generator/nature.rs, crates/lumap-sources/src/bands.rs, crates/lumap-sources/src/live_input/camera/ffmpeg.rs, crates/lumap-vision/src/spots.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: scenery. Goes on: one surface or a spot on the wall photo.

Pitch: A real candle that was never lit has a flame of light on its wick, and when you blow, it
goes out with a curl of smoke.

The moment: The first person leans in, blows at a candle that is not burning, and it goes out.

How it works: Click the tops of real candles (or cups, or a paper cake) in the scan's wall photo,
up to twelve. Each gets a flame and a soft halo on whatever stands behind it. The computer's
microphone listens only for the low rush of breath: about a quarter second bends the flames, half
a second puts them out one after another from a side you did not choose. To light one, hold your
phone's torch at the wick for a second and it catches. No microphone: a button, a closed fist or
the phone remote does it. No scan: place the flames by hand on the canvas.

Settings: `Candles` (1 to 12 places); `How hard to blow` (easy / normal / lungs, default normal);
`Relights itself` (never, or after 5 to 120 s, default never).

Built from: the flame in `crates/lumap-sources/src/generator/nature.rs`; `BandMeter` in
`crates/lumap-sources/src/bands.rs`; the ffmpeg camera reader in
`crates/lumap-sources/src/live_input/camera/ffmpeg.rs` as the model for a microphone reader;
`SpotTracker` in `crates/lumap-vision/src/spots.rs`.

Hard part: lumap has no live microphone level today (the companion's microphone gives words only),
and music also has low sound. Compare with what lumap itself is playing, and need breath-shaped
noise with no beat. The microphone opens only while this is on the wall, says so on screen, and
keeps nothing but one loudness number.

Done when: recorded clips of breath put it out and clips of speech, a song and a door slam do not;
on the rig, three people in a row manage it without being told how.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-blow-it-out.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
