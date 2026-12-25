---
id: roomfx-first-seven-hear-the-room
title: Room effects: the first seven react to intensity, the beat, lamps and clutter
status: open
priority: 1
area: looks
files: [crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Trace, Letters, Shadow fill, Shadow monsters, Snow, Bounce and Marble run get only colour, speed and text (lumap-session/src/room.rs 452); they cannot react to intensity, beat, lamps or clutter, and a negative speed is not clamped for them (room.rs 464). Done: all seven take the same drive as the later eight, speed is clamped, and a test moves each drive value and sees the picture change.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

## Done looks like

- Trace, Letters, Shadow fill, Shadow monsters, Snow, Bounce and Marble run get the same drive values as the later eight (intensity, the beat and sound level, lamps, clutter, camera). `RoomTuning`'s comment "the first seven effects draw as they always have and do not read it" becomes untrue and is changed.
- Speed is clamped for every room effect: a negative or non-finite speed draws a still or forward-moving picture, never a clock that runs backwards. Test with -1, 0 and NaN.
- A unit test per effect moves each drive value from 0 to 1 and finds the picture changed; and with every value at its default the picture is what it was before the change (an old show looks the same until somebody moves a slider).
- The UI test `a_light_effect_shows_its_tuning_with_midi_learn_and_the_first_seven_do_not` in `room_fx_tests.rs` is changed to say the first seven show the tuning too, and drives one slider on one of them through the UI.

## UI/UX

- Where: Design > Library, filter *Room FX*, the effect's panel. The first seven gain the sliders the other eight have, with the same words: *Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*. No new names.
- Each slider keeps its accessible name, its MIDI learn entry and its address (`/source/<id>/intensity` and the others), so OSC, MIDI, cues and undo work without more code. One drag is one undo step.
- A hover line says in plain words what the slider does for this effect ("More snow", "Letters fall faster on loud passages"). Where an effect cannot use a value (Trace has no particles), leave that slider out for it, do not show a slider that does nothing.
- *Respect keep-dark clutter* on by default is a change for old shows only if it was not read before: keep old shows as they looked (default that reproduces today's picture) and say so in the change.
- During a show: values move live from a controller; nothing else changes. Guide: `docs/design/room-effects.md`, the paragraph that says what the content panel sets. CHANGELOG under Added.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: 'all fifteen' / 'the fifteen built-ins' now reads 'every room effect'; more are being added.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U3: four to-dos change Shadow monsters / Shadow fill in crates/lumap-vision/src/shadowplay.rs: shadow-tricks-keep-out-of-faces (safety, first), roomfx-pops-and-whites, roomfx-first-seven-hear-the-room, roomfx-the-rest-to-4-7. Take them in that order, one at a time.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1: roomfx-every-effect-gets-the-kit (p1) needs it and now says so in depends.
