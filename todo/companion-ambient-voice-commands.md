---
id: companion-ambient-voice-commands
title: Tell the companion from lumap itself (user_message events), and let scanned features name places
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-session/src/state/companion_mic.rs, crates/lumap-core/src/companion/places.rs, crates/lumap-session/src/state/ambient_ask.rs]
depends: []
added: 2026-12-14
---
The companion's AI can already read and change the ambient scene by name with no camera: `GET` / `POST /api/companion/ambient`, the MCP `companion_ambient` and `companion_ambient_change` tools, the SDK's `ambient()` / `change_ambient()` (`changeAmbient` in Node), `/lab/act` `{"do": "companion", "ambient": {...}}`, and the bus commands `ambient_add_piece` ... `ambient_set_piece`, `set_surface_nicknames` and the `ambient` query (see `docs/companion.md`). Surfaces have nicknames (the surface inspector's *Also called*), and `lumap_core::companion::places::resolve_place` takes ids, names, nicknames, "surface N" and positions.

What remains:
1. A "Tell the companion" box in the companion card (and transcripts from the mic helper, when one is set) published as `user_message` events on `/api/companion/events`, so an outside AI can be told things from lumap itself; with no outside AI and the Co-Pilot set up, the native Co-Pilot answers them. The companion says what it did in a bubble (an `ambient_changed` event is already pushed for each change).
2. With a scan, let `resolve_place` also take the scan's named features ("the door", "the bowl") as places, before the position words.

Done looks like: a UI test types into the box and sees a `user_message` event in `cached_companion_events_json`; a places test with a scan's features resolves "the door".
