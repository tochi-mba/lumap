---
id: room-fx-light-and-relief
title: Implement 4 light/architectural Next-Gen Room FX (Topography, RoomArcs, Kintsugi, ShadowPortals) + Library UI & thumbnails
status: open
priority: 2
area: render
files: [crates/lumap-core/src/project/camera.rs, crates/lumap-vision/src/lib.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/steps/content_previews.rs, crates/lumap-app/src/editor/panels/command_palette.rs]
depends: [room-fx-fields-and-signals]
added: 2026-12-13
---
Build 4 crisp architectural/light Room-Aware FX in `crates/lumap-vision/src/room_fx/`, complete UI inspector controls, procedural library previews, and Command Palette integration.

What & Why:
- Architectural highlights (`Topography`, `RoomArcs`, `Kintsugi`, `ShadowPortals`) exploit `scan.relief` 3D parallax, `Corner` anchors, `steps` depth cliffs, and `unreached` shadow boundaries cleanly even with zero live camera running.

Changes:
1. Add `Topography`, `RoomArcs`, `Kintsugi`, and `ShadowPortals` to `RoomEffect` (`camera.rs`) and `crates/lumap-vision/src/room_fx/`:
   - `Topography` ("Living Relief Contours"): analytical gradient-normalized (`fwidth`) elevation isolines over smooth `relief` + pseudo-3D normal specular shading from moving/controller virtual 3D lamp (`blur_px`-adaptive stroke weight, `edge_dt` fallback on flat walls).
   - `RoomArcs` ("Tesla Architecture"): 5-level midpoint-displacement fractal plasma arcs jumping across `Corner`/`Ledge`/relief-peak graph + controller beacon + raised hands, with decaying phosphor buffer and optional DS4 micro-rumble trigger wired in `live.rs`.
   - `Kintsugi` ("Architectural Kintsugi"): geodesic arrival shockwaves melting `edges` and `steps_proj` depth seams into warm incandescent blackbody-tinted gold veins (`controller_pos` wave origin).
   - `ShadowPortals` ("Abyssal Shadow Leaks"): animated plasma rims & 750 rising ember wisps along `unreached_edges` cast-shadow blind spots (plus live person shadow borders when active, `steps_proj` fallback in empty rooms).
2. Wire into `room.rs`, extend `panels/steps/room.rs` inspector with `Intensity`, `Audio reactivity`, `Respect keep-dark clutter`, `Live camera reaction`, MIDI learn buttons & scan-layer capability badges (`scan_tags`), add procedural tile previews for every `RoomEffect` in `content_previews.rs`, and add Command Palette actions (`command_palette.rs`).

Done looks like:
- Unit tests verify `Topography` contour isoline alignment on synthetic relief domes, `RoomArcs` anchor connectivity + bounded phosphor fade, `Kintsugi` geodesic wavefront progression on depth steps, `ShadowPortals` rim isolation to shadow borders, UI inspector controls, and non-empty Library tile previews for all 15 `RoomEffect`s.
