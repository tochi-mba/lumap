---
id: roomfx-overgrowth-fills-the-wall
title: Overgrowth: the vine fills the wall and withers, instead of eating its own tail
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/vines.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Best rated (4.0) with a likely bug: add() overwrites the oldest segment once the 2200-segment ring is full (vines.rs 278-286), at full glow, so by the audit's estimate the ring turns over in 4-5 s, the 45 s wither never plays and the wall never fills. Confirm on film first. Done: growth slows as the ring fills, the oldest wither before they are reused, and a test runs two minutes and finds segments at every age.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## Done looks like

- First: film it (`--film 120` for this effect) and write down what is seen. If the ring does not turn over in a few seconds, say so in the task and correct the plan before changing code.
- `add()` in `vines.rs` no longer overwrites a segment at full glow. Growth slows as the ring (`SEGMENTS`) fills, and the oldest segments wither over their full time before their place is used again.
- A test in `vines_tests.rs` runs two minutes at default drive and finds segments at every age band from new to withering, and a wall covered to a stated share. A second test at full intensity with sound finds no segment removed while brighter than a stated low level (no pop).
- How it starts and ends: sprouts from the rims as today; when the look is taken off, what is there withers over about 2 s (or uses the kit's way out, if roomfx-every-effect-gets-the-kit is in).
- Frame time before and after, inside 8 ms, with the ring full.

## UI/UX

No new control. A person sees the vine go on to cover the wall over minutes and die back at its oldest end, where today it stays one short moving patch. The Library tile and its name (*Bioluminescent overgrowth*) stay; retake the tile's picture if it shows the old look (`render_doc_screenshots`, see CLAUDE.md). Safety: no flash, no full white on the tips' bloom. Guide: `docs/design/room-effects.md` if it says how far the vine grows. CHANGELOG under Fixed.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, prove): Written 2026-12-22, proved: tests pass, reviewed: see docs/plans/untested/roomfx-overgrowth-fills-the-wall.md. Left: the 2 s wither when the look is taken off; the frame time with the plant full, inside 8 ms (measure_two_minutes_at_the_default_drive); a flash count; whether an open net over two thirds of the wall looks full enough on film and on the rig; the Library tile's picture.
