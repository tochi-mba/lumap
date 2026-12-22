---
id: roomfx-clocks-and-raw-masks
title: Room effects: clocks that do not run out, and people read from a steadied mask
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/vines.rs, crates/lumap-vision/src/room_fx/fireflies.rs, crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-vision/src/room_fx/portals.rs, crates/lumap-vision/src/room_fx/topography.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Clocks: f32 time in Vines, Fireflies and Ripples runs double speed from about 6 days and stops from about 12 (Ripples' lamp hum from about 3); Portals casts its clock to f32 (portals.rs 248) - a week-long room hits this. Relief contours' bright index lines jump to their neighbours every 12.5 s when the drift wraps (topography.rs 122, 201). Firefly wander is x-only and frame-rate dependent (fireflies.rs 472). Raw camera mask: Shadow portals' outline round people flickers (portals.rs 193), a still person fizzes in Wave tank (ripples.rs 243). Done: time is f64 or wrapped on a period, the contour wrap is seamless, wander is per second in both axes, the three effects read one temporally smoothed mask, and a test runs each at a clock of 30 days.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## Done looks like

- Vines, Fireflies, Ripples and Portals keep time in f64, or wrap it on a period that shows no seam. A unit test beside each (`vines_tests.rs`, `fireflies_tests.rs`, `ripples_tests.rs`, new ones for portals and topography) sets the clock to 30 days and finds the picture still moving at the speed it had at one minute.
- Relief contours: a test draws the frame just before and just after the drift wraps and finds no bright line that jumped.
- Firefly wander: the same path at 30 and at 60 frames a second, and movement in y as well as x.
- Shadow portals and Wave tank read one mask smoothed over time, made once a frame in `room.rs` and not once per effect. A test feeds a still person with camera noise and counts changed outline pixels from frame to frame: fewer than before, with the number in the test.
- Frame time printed before and after, inside 8 ms.
- This is five small faults. If one change gets long, do the clocks first and the smoothed mask second.

## UI/UX

No new control and no new words. What a person notices: a room left running for a week still moves at the right speed, the contour lines do not jump, and the outline round a person standing still does not fizz. Nothing changes in a saved show. During a live show nothing new appears and blackout works as before. Guide: no change unless `docs/design/room-effects.md` states a run time; CHANGELOG line under Fixed, in plain words ("Room effects no longer speed up or stop after days of running").

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
