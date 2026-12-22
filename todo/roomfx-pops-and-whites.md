---
id: roomfx-pops-and-whites
title: Room effects: no pops, no pure white: Kintsugi, Snow, Letters, portals, monsters
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/kintsugi.rs, crates/lumap-vision/src/room_fx/portals.rs]
depends: [shadow-tricks-keep-out-of-faces]
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Kintsugi: a beat restarts the wave with a pop and runs a Dijkstra on the render thread (kintsugi.rs 207); at rest the seams are dull red-orange, not gold (RESTING = 0.22). Snow stops and restarts at its 4000 cap (snow.rs 66). Letters drops its oldest resting letters all at once (letters.rs 273). Every portal ember is born pure white (portals.rs 296). Monster blinks are one-frame switches with pure white eyes (shadowplay.rs 529). Done: each is eased or recycled one at a time, whites are capped and tinted, the Dijkstra is off the render thread or cached, seams rest gold.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives

- The effects: `crates/lumap-vision/src/room_fx/` (arcs, fireflies, kintsugi, portals, ripples, topography, vines, waterfall; the shared kit is `fx_kit.rs` and `light_kit.rs`), with `crates/lumap-vision/src/letters.rs`, `shadowplay.rs` and `physics/snow.rs` for the older ones.
- What drives them each frame: `crates/lumap-session/src/room.rs` (`render_room_effect`), `room/light_fx.rs`, `room/nature.rs`, `room/signals.rs`. The tuning a show keeps is `RoomTuning` in `crates/lumap-core/src/project/room_tuning.rs`.
- Where a person meets them: Design > Library, filter *Room FX*; the sliders (*Intensity*, *Audio reactivity*, *Respect keep-dark clutter*, *Live camera reaction*) are in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, *Big moment now* in `room/moment.rs`, and the UI tests in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`.
- Line numbers above are the audit's of 2026-12-22 and may have moved: find the function, not the line.
- Frame time: `cargo run -p lumap-session --example room_fx_sheets -- --film 20` prints "ms a frame, ms at worst" for each effect. The target is 8 ms a frame. Paste the line before and after into the change.
- Flashing: generators have a counter (`crates/lumap-sources/src/generator/flash_tests.rs`, no more than 3 flashes a second). Room effects have none (not found by grep for "flashes a second" under lumap-vision): use the same way of counting.

The other files: Snow is `crates/lumap-vision/src/physics/snow.rs`, Letters `crates/lumap-vision/src/letters.rs`, the monsters `crates/lumap-vision/src/shadowplay.rs`.

## Done looks like

One test per fault, each able to fail on today's code:

- Kintsugi: a beat during a running wave does not cut it; the new wave eases in. The shortest-path search does not run on the render thread on a beat (cached per scan, or done on a worker); the frame time on a beat is printed and inside 8 ms. At rest the seams read as gold: state the colour and test its hue.
- Snow: at its cap it recycles flakes one at a time; a test at the cap finds the count of falling flakes never drops to zero.
- Letters: the oldest resting letters fade out one by one; a test finds no frame where more than a stated few leave.
- Portals: embers are born tinted and capped, not pure white.
- Monsters: a blink eases over several frames; the eyes are capped and tinted. shadow-tricks-keep-out-of-faces changes where the eyes go: whoever comes second keeps the other's fix.
- For all: no pixel at full white, and no more than 3 flashes a second, at full drive.

## UI/UX

No new control and no words change. A person sees five effects stop jumping: no pop on the beat, no moment with no snow, no block of letters gone at once, no white sparks, no hard blink. Safer for eyes and for people who are sensitive to flashing. Old shows look slightly different (gold seams, softer whites): say so in the CHANGELOG under Changed. Guide: `docs/design/room-effects.md` only where it names a colour.

## Split when taken

Five effects, five small changes; they share no code. Kintsugi first (it is the only one with a cost on the render thread), then monsters and portals (whites), then Snow and Letters.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U3: four to-dos change Shadow monsters / Shadow fill in crates/lumap-vision/src/shadowplay.rs: shadow-tricks-keep-out-of-faces (safety, first), roomfx-pops-and-whites, roomfx-first-seven-hear-the-room, roomfx-the-rest-to-4-7. Take them in that order, one at a time.
