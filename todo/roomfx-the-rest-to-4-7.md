---
id: roomfx-the-rest-to-4-7
title: Room effects: Letters, Shadow fill, Shadow monsters, Marble run, Bounce, Trace up to 4.7
status: open
priority: 2
area: looks
files: []
depends: [roomfx-every-effect-gets-the-kit, roomfx-first-seven-hear-the-room]
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. After the kit and the drive are in, the audit's order of need is Tesla arcs, Letters, Shadow fill, Shadow monsters, Marble run, Bounce, Trace, Relief contours, Kintsugi, Snow, Cascade and pool, Wave tank, Shadow portals, Fireflies, Overgrowth (the middle of that order is an estimate from code). Split this into one task per effect when taken: film it, rate it, change the three things that buy most, film again; done for an effect is 4.7 or better from a rater who did not write the change.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## Done looks like, for each effect

- A film of 20 s before and after, in a dark scene and with music, kept with the change (or its path named).
- A rating of 4.7 or better from somebody who did not write the change, with one line saying what they looked at. A rating from the author does not count (CONTRIBUTING.md, "Work done by agents").
- The three things changed are named, each with a test that fails on the old code.
- Frame time before and after, inside 8 ms. No more than 3 flashes a second, no full white.
- What the wall shows at the start and at the end (a way in and out of about 2 s) and what it does with music and with a person in front of it, in one line each.

## UI/UX

Per effect: the tile's name stays, its picture is retaken; no new slider unless one of the three changes needs it, and then it has a plain name, an accessible name, an address and one undo step per drag. Shadow fill and Shadow monsters are also changed by shadow-tricks-keep-out-of-faces (light never inside the shadow, so never on a face): do that one first for those two. Guide: `docs/design/room-effects.md`. CHANGELOG: one line per effect.

## Split when taken

`files:` is empty because this is a holder. When taken, add one task per effect and finish this one, in the audit's order: Letters, Shadow fill, Shadow monsters, Marble run, Bounce, Trace, then Relief contours, Kintsugi, Snow, Cascade and pool, Wave tank, Shadow portals, Fireflies, Overgrowth. Tesla arcs and Overgrowth already have tasks of their own (roomfx-tesla-arcs-stop-flickering, roomfx-overgrowth-fills-the-wall): do not add them twice.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U3: four to-dos change Shadow monsters / Shadow fill in crates/lumap-vision/src/shadowplay.rs: shadow-tricks-keep-out-of-faces (safety, first), roomfx-pops-and-whites, roomfx-first-seven-hear-the-room, roomfx-the-rest-to-4-7. Take them in that order, one at a time.
