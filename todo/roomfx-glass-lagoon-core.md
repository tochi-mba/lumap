---
id: roomfx-glass-lagoon-core
title: Glass Lagoon: clear water, glass bubbles and sky that meet your real shelves
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs, crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-core/src/project/camera.rs, crates/lumap-session/src/room/nature.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/panels/steps/room_previews.rs, crates/lumap-core/src/looks/occasions.rs, crates/lumap-session/examples/room_fx_sheets/main.rs]
depends: []
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

## What a person sees

A new tile in Design, Library, Room FX: **Glass Lagoon**, with a drawn picture of a water line and bubbles. One press puts it on the whole wall, as the other room effects do.

On the wall, over about five minutes and then round again, never twice the same:
1. **Sky.** The upper wall is a deep blue that fades to black at the top and at the edges of the light (a projector cannot make black, so most of the room stays dark). Slow ribbons of light, cyan into leaf green, hang in it. A soft sun glow sits where the light comes from.
2. **Bubbles.** Glass bubbles rise from real ledges and from the bottom, drift round the real edges the scan found, gather under a shelf, slide out and go on. Each has a thin bright rim, one small sharp highlight on the upper left, a softer glow on the lower right and a faint film of colour. Sizes are uneven; most are small, a few are large.
3. **Water.** A water line rises slowly from the floor to about a third of the wall, level across the picture, with a bright meniscus that swells gently. Below it the wall is deep aqua fading down to black, with a slow net of caustic light and soft rays from the surface. Bubbles that reach the line open into a ring and are gone. Real ledges under water get a wet highlight; ledges above it grow short grass with dew.
4. A **big moment** (the button *Big moment now*, or the beat when sound reaction is on): a shoal of bubbles leaves every ledge at once and the ribbons brighten a little. No brighter than the rest.

One light for everything: above, slightly left. Small white highlights only; more than half the wall stays quiet.

## Rules it must keep (each with a test)

- **Light and people (D1).** It takes the people's mask and the clutter mask every other nature effect takes, keeps its peak under two thirds of full light (half on a pale wall), and fades to nothing at the border of the light. The dark-wall fault that hides people from the camera is not this task's to mend, but the plan must say plainly that it applies.
- **Flashes (D7).** No part of the wall the size of a hand or larger may rise by a tenth of full light more than twice in any second, at any speed setting, with the beat and the trigger hammered and the people's mask flickering. Until the one limiter at the output exists the effect holds this itself: every large change is slow by construction, and a limiter on the mean light of each block of the picture (rise at most a quarter of full light a second, in real time, not effect time) catches what is not. Small glints are let through: they are far below the size that counts. A test counts rises per block over a minute, as the generators' flash test does.
- **No marching stripes.** Grass, rays and sheens are uneven in spacing and never more than five clear light and dark pairs across a wide area.
- **Nothing saturated red.** Not in any palette.
- **Deterministic.** Same seed, same steps, same picture. Pure code in lumap-vision: no clock, thread or file.
- **Time.** Under 8 ms a frame at 640 by 360 on the content thread's budget; the example prints it.

## Where it lives

`crates/lumap-vision/src/room_fx/glass_lagoon/` as a folder (water, bubbles, sky, meadow, the block limiter, the palettes), a `Sim` in `crates/lumap-session/src/room/nature.rs`, the variant and its label, colour, blurb and inputs in `crates/lumap-core/src/project/camera.rs` (and the test there that pins `ALL`), one arm in `crates/lumap-session/src/room.rs` (that file is at 998 of 1000 lines: add nothing else there), the tile picture in `room_previews.rs`, search words in `crates/lumap-core/src/looks/occasions.rs`, the slug in autoshow, the sentence for *Big moment now*, `docs/design/room-effects.md`, `docs/terms.json`, the lumap-show skill's project-format list, CHANGELOG, a try-out card. Wind Tunnel (unlanded) touches the same lists: whoever lands second merges the lists by hand.

## Done looks like

- The tile is in the Library, found by typing "aero" or "bubbles", and one press shows it; a UI test drives that, the settings and undo.
- `cargo run -p lumap-session --example room_fx_sheets` (or the effect's own example) writes contact sheets and a film of five minutes on the stage rooms (bare wall, shelves, three lamps, people), and the lead has looked at them.
- The tests above pass; `border_tests`, `moments_tests` and the session tests that loop over every effect pass with it in.
- A try-out card says what to look at on the real rig: whether glass reads as glass at the wall's distance, whether the water line is level, whether the slow light feels calm or dull, and that nobody is lit in the face.

## Left for the other tasks

Answering people and lamps beyond what the nature effects get for free (roomfx-glass-lagoon-answers-people), choosing scene, colours, amount and water height (roomfx-glass-lagoon-scenes-and-colours), the style pack, looks and fonts (library-glass-lagoon-style, wall-fonts-to-choose), one world across several projectors and sound (later).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): THE OWNER'S RULE, 2026-12-22: 'i dont want the new frutiger aero room fx to use any assets already in our library'. Everything Glass Lagoon draws is new and lives in its own folder: it calls, wraps or copies no other room effect's drawing (not the Ripples water grid, not Waterfall's particles, not Northern lights), no look or generator (not the caustics in the generators), no widget, creature or 3D thing, and no image, sprite, texture, sound or font file. Only the plumbing every effect must use is shared: the frame, the drive and inputs, what the scan knows about the room, the people's mask and the clutter mask, the big-moment timing, the registration lists. Its glow is its own (not the shared bloom or afterglow). No test for this (the owner said none is needed): the lead checks it by reading the code. The tile's picture is drawn new too. This replaces 'Where it lives' wherever that suggested reusing Ripples or Waterfall.
