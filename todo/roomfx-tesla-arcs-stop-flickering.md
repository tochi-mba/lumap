---
id: roomfx-tesla-arcs-stop-flickering
title: Tesla arcs: strikes are eased events under three a second, soft and bloomed
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/arcs.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Worst rated (1.5). 7 bolts a second times intensity, up to 31 with sound and a trigger (arcs.rs 225), each flat white (252), not anti-aliased (189): flicker well over 3 Hz by design, which is also a photosensitivity fault. The 'raised hand' is the first noisy mask pixel (103). Done: a strike is an eased event with re-strikes, never more than 3 flashes a second whatever the drive; segments anti-aliased with bloom and a capped white; light_edges_near at each strike so the room's real edges flash; the hand is the smoothed mask's top; a test counts flashes a second at full drive.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## What a person should see

A dark wall. Now and then a bolt reaches from one real edge or lamp to another, lights the edges near it for a moment, strikes again once or twice more faintly along the same path, and fades over about half a second. Loud music brings bolts more often and brighter, never faster than three flashes a second. A raised hand or a controller's trigger draws the next bolt to it. It ends by the last bolt fading, not by a cut.

## Done looks like

- The rate in `Arcs` (the line `let rate = 7.0 * unit(drive.intensity) * (1.0 + 2.0 * audio) + 10.0 * unit(drive.trigger)`) is replaced by strikes that are events with a rise, re-strikes and a fall. A test at full intensity, full sound and a held trigger counts flashes a second on the drawn frames the way `generator/flash_tests.rs` does: 3 or fewer. The existing test with the comment "Seventeen bolts a second" is rewritten, and the change says why the old number was wrong.
- No pixel at full white: the core is capped and tinted. Segments are anti-aliased and bloomed (a 1 px line at a third of 1080p is 3 projector pixels).
- `light_edges_near` (fx_kit.rs) is called at each strike so the room's own edges flash with it.
- The hand is the top of the smoothed mask (see roomfx-clocks-and-raw-masks), not the first noisy pixel; a test with noise and no hand finds no bolt drawn to the noise.
- Frame time before and after, inside 8 ms.
- Filmed at 20 s in a dark and a bright scene and looked at; rated by somebody who did not write the change.

## UI/UX

- Where: Design > Library, filter *Room FX*, tile *Tesla arcs*. Same sliders as today. *Intensity* now means how often and how bright a strike is, not how fast it flickers: the hover line says "How often lightning strikes. It never flashes more than three times a second."
- *Big moment now* and the controller's trigger still bring a strike at once; pressed again within a third of a second it brightens the running one, it does not add a flash.
- Retake the tile's picture so it shows one soft bolt, not a white web.
- During a live show nothing else changes; blackout cuts it at once.
- An old show with Tesla arcs looks calmer. That is the point: say it plainly in the CHANGELOG under Changed ("Tesla arcs no longer flickers: strikes are slower and softer, for comfort and for people sensitive to flashing"). Guide: `docs/design/room-effects.md`, the lines on Tesla arcs and the one that promises "the wall never flashes more than three times a second", which becomes true for this effect.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a84f8290395d12e95): Written 2026-12-22, NOT built or run, and it is a photosensitivity limit: the flash test must run and a second agent must review it before merging. See docs/plans/untested/roomfx-tesla-arcs-stop-flickering.md. Still to write: the hover line on Intensity and the tile's new picture.
