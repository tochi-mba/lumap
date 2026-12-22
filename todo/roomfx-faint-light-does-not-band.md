---
id: roomfx-faint-light-does-not-band
title: Room effects: faint glows keep their colour levels
status: open
priority: 1
area: render
files: [crates/lumap-vision/src/paint/light.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Light is stored premultiplied in 8 bits and divided back out (paint/light.rs 51, 32), so every faint glow has few colour levels and bands on a wall. Done: the effects' working buffer is 16 bit or float with dither on the way to 8, a test draws a slow ramp under 5 % and counts its levels, and the frame time is measured before and after.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## Done looks like

- The working buffer the effects add light into (`crates/lumap-vision/src/paint/light.rs`) holds 16 bit or float values, and is dithered once on the way to the 8 bit frame.
- A test in `crates/lumap-vision/src/paint/tests.rs` draws a slow ramp from 0 to 5 % and counts distinct output levels across it: at least as many as an 8 bit ramp drawn straight, and no run of equal pixels longer than a stated width.
- The dither is the same on every run with the same seed, so goldens and films stay repeatable, and it does not shimmer from frame to frame on a still picture (a test compares two frames of a still glow).
- Frame time before and after, inside 8 ms; memory per effect stated (a float buffer at 640x360 is small, say the number).
- Look at a film of Fireflies and Kintsugi on black, and say in the hand-back that it was looked at.

## UI/UX

No UI: no control and no words change. A person sees faint glows fade smoothly on a dark wall where they showed steps before. During a show nothing else changes; black stays true black (the dither must not lift a black pixel, test it), so no grey rectangle appears on the wall. Guide: none. CHANGELOG: one line under Fixed.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1: it changes the buffer in paint/light.rs to 16-bit and must come before roomfx-every-effect-gets-the-kit (p1), which now depends on it.
