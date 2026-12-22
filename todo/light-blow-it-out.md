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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** the flame is `GeneratorKind::Candle` ("Candlelight") drawn in crates/lumap-sources/src/generator/nature.rs; `BandMeter` in crates/lumap-sources/src/bands.rs; `SpotTracker` in crates/lumap-vision/src/spots.rs. There is no live microphone level in the tree (the to-do says so; todo/look-sing-to-the-door.md has unmerged microphone work on a local branch: agree with it on one microphone reader, not two). The Light tiles are drawn by `render_light_tiles` in crates/lumap-app/src/editor/panels/steps/content_drop.rs (`Tile::LastLight`, `Tile::BorrowColour` and `Tile::HiddenStrip` in panels/steps/content.rs are the models); a tile built as a `RoomEffect` (crates/lumap-core/src/project/camera.rs) also needs its drawing in `OWN` in panels/steps/room_previews.rs. UI tests for these live in crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs and content_tests.rs.

**On the wall:** up to twelve small flames, each about a finger high on the real wick, yellow with a blue root, with a soft warm halo on what stands behind. They sway a little. Blown: they lean away, go out one after another over half a second, and a thin curl of grey smoke rises and fades in two seconds. It starts with the flames catching one by one; it ends when all are out (and relights itself only if set to). Music: none; it listens for breath only. People: breath, a closed fist, a button or the phone.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, a tile "Blow It Out" with a picture of one flame leaning. Hover: "Flames of light on your real candles. Blow, and they go out."
- Placing: after the press, the scan's wall photo opens with "Click the top of each candle (up to 12)". Each click shows a small flame; click one again to remove it. **Done** ends it. No scan: "Drag each flame to its candle" on the canvas.
- The microphone: the first time, a question in the editor before anything is opened: "Blow It Out listens for breath through this computer's microphone, only while it is on the wall. It keeps one loudness number and nothing else. Nothing is saved or sent." **Allow the microphone** / **Use a button instead**. While it listens, the editor shows a microphone pill in words ("Microphone on: Blow It Out"); when the look leaves the wall the microphone closes and the pill goes.
- No microphone, or it was refused by Windows: the look still works; its settings say "No microphone: use the button, a closed fist or the phone" and show **Blow** as a button.
- Settings, with their labels: "Candles", "How hard to blow" (easy / normal / lungs), "Relights itself" (never, or after 5 to 120 s). **Light them again** is a button and a phone remote button.
- Experts: an address to blow and to relight, in the family of the look's other addresses.
- Use: one press puts it on the wall; one undo takes it away. Each setting is a labelled control with a spoken name, reached with Tab, and one undo step a change. Settings that matter live get a parameter address (`get_param` and `apply_patch` in crates/lumap-core/src/project/params.rs), so cues, OSC and MIDI reach them.
- Live show: it is content, so nothing of the editor reaches the projector and Blackout covers it at once. Anything that takes photos or shows test light (a correction round) is refused during a show with "Not during a show".
- No state is told by colour alone.

**Safety:** small warm flames, far from full white; flicker is slow (a candle's, well under three changes a second); going out is a fade, never a flash. The halo is on the wall behind, not aimed at faces.

**Frame time:** 8 ms a frame is the target. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (set-up) given apart in the pull request; then a minute on a wall or in Wall Sim with no `frame.slow` line in the log that names it (docs/developers/logs.md). Twelve flames are small boxes; the microphone is read on its own thread.

**Privacy:** a microphone is opened. A reviewer who did not write it reads it; the test for "one number only" reads what leaves the reader's thread.

**Done looks like, besides the clips above:** the clip test (breath puts it out; speech, a song and a door slam do not) runs in CI on recorded-shape fakes; a UI test presses the tile, answers **Use a button instead**, presses **Blow** and finds all flames out, then **Light them again**; a test that the microphone is not open before the question is answered and is closed when the look is removed; docs/design/library.md; CHANGELOG.md.

**Split when taken:** 1. The flames, placing them, the button, the fist and the phone (no microphone). 2. The microphone reader with its question and pill. 3. Breath against speech and music. 4. Lighting one with a phone's torch.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-blow-it-out.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
