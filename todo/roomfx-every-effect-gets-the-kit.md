---
id: roomfx-every-effect-gets-the-kit
title: Room effects: bloom, afterglow, easing and big moments for every room effect, not only Fireflies
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/fx_kit.rs, crates/lumap-vision/src/room_fx/light_kit.rs]
depends: [roomfx-first-seven-hear-the-room, roomfx-faint-light-does-not-band]
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. The biggest lever: room_fx/fx_kit.rs (Afterglow, light_edges_near, easing, BigMoments) and paint/light.rs Bloom are used by Fireflies only; the other 14 have none. All draw at a third of the projector (640x360 for 1080p) at 30 fps, so a 1 px line is 3 projector pixels. No effect has a beginning or an end of its own; a cue crossfade is the only ending. Done: each effect goes through the kit (bloom on its brightest, afterglow on what moves, eased starts and stops, one big moment on a loud passage), each has a 2 s way in and out, and the frame time of each is printed before and after and stays inside the budget.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## Done looks like

- Every room effect goes through the kit: bloom on its brightest light, afterglow on what moves, eased starts and stops, and one big moment on a loud passage. Where an effect truly gains nothing from one of them, the change says which and why.
- Each has a way in and a way out of 2 s. The way out plays when the look is taken off its surface or the cue leaves it, so no effect ends by a cut. A unit test per effect starts it, stops it and finds no frame-to-frame jump in mean brightness above a stated limit.
- A UI test in `room_fx_tests.rs` puts each effect on a wall and presses *Big moment now*: the button is there for every room effect (today only for those that have one, see `big_moment_now_is_a_button_on_effects_that_have_one`).
- Frame time for every room effect printed before and after and inside 8 ms at a third of 1080p; the kit must not make the slowest one slower than the budget.
- Safety, checked by a test at full drive with sound: no more than 3 flashes a second, no full white (a capped, tinted white), a big moment brightens over at least a third of a second.

## UI/UX

- A person finds the effects where they are now (Design > Library, filter *Room FX*). No new card. *Big moment now* appears on every effect's panel and in the live console's *Big moments* list, with the name the list uses today ("Big moment of Tesla arcs").
- Words stay plain: the button says what happens, not "bloom" or "afterglow". Those are not settings a person sets.
- Every button keeps an accessible name that is unique per effect, and is reachable by Tab. The big moment already has an OSC address listed in `panels/steps/osc_addresses.rs`; check every room effect answers to it, and that the phone remote's host page can press it if it can today.
- During a live show the way in and the way out run on the projector only as light; no editor UI is drawn there, and blackout cuts to black at once, not after the 2 s way out.
- Old shows look a little different (softer, with glow). Say so in the CHANGELOG. Guide: `docs/design/room-effects.md`, the part on big moments and on what each effect does with sound.

## Split when taken

One change cannot do every room effect well. In order: (1) the kit made usable by any effect, with the way in and out and the flash and white test, proved on Tesla arcs (see roomfx-tesla-arcs-stop-flickering) and one of the first seven; (2) the four light effects (Relief contours, Kintsugi, Shadow portals, Tesla arcs); (3) the nature ones (Cascade and pool, Overgrowth, Wave tank); (4) the first seven (after roomfx-first-seven-hear-the-room).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: 'all fifteen' is 'every room effect' (ten-more-room-effects and five-generative-room-effects add more). Added to depends: roomfx-first-seven-hear-the-room, and roomfx-faint-light-does-not-band (it changes the buffer in paint/light.rs to 16-bit, so it comes before the kit). The new effects (ten-more-room-effects, five-generative-room-effects, christmas-in-the-room, room-*) should go through the kit once it is there.
