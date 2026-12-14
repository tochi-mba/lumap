---
id: companion-ambient-voice-commands
title: Talk to the companion to change the ambient scene: remove the clock, put the globe on surface 2, by nickname, no camera needed
status: open
priority: 1
area: ambient
files: [crates/lumap-core/src/command/mod.rs, crates/lumap-core/src/command/meta.rs, crates/lumap-core/src/command/catalog.rs, crates/lumap-session/src/state/companion_mic.rs, crates/lumap-session/src/assistant_bus.rs, crates/lumap-session/src/state/ambient_studio.rs]
depends: []
added: 2026-12-14
---
The user wants to say to the companion (voice or typed, on the ambient screen itself) things like "I don't like the clock", "put a globe on the wall in front", "put the globe on surface 2" or "on the shelf" (a surface's nickname), and see the ambient scene change. It must work with NO camera: the companion knows the room from the mapped surfaces, their names and nicknames and positions, and the ambient pieces on them; a camera, when there is one, only adds (e.g. 'the wall in front' from the scan), never required.

Today: the companion can speak bubbles and hears the mic through an STT helper (LUMAP_STT_CMD), but only forwards UserSpeech events to an outside agent; the native Co-Pilot can run bus commands after approval, but the bus has no ambient-piece commands (only show/hide/enable ambient), no surface nicknames, and 'surface 2' is not resolved. A Globe exists as a 3D illusion source but may not be placeable as an ambient piece.

Changes:
1. Bus commands (with meta, catalog example, dry run, undo, show-mode policy): ambient_add_piece (surface, content: widget / look / soundscape / 3D illusion such as Globe, optional zone), ambient_remove_piece (by id, by what it shows e.g. 'the clock', or by surface), ambient_replace_piece, ambient_move_piece, ambient_set_piece (visible, blend, day parts), plus a query listing pieces with what they show and where.
2. Surface nicknames: an optional list of aliases per surface (serde default, no schema bump), editable in the surface inspector, used by a resolver that takes an id, a nickname, 'surface N' (layer order or the label shown), or a spatial phrase from the surfaces' positions on the projector ('left', 'in front' = largest/most central) with no camera; with a scan, also the scan's named features. Ambiguity asks back instead of guessing.
3. Route what the companion hears or is typed to the native Co-Pilot when Co-Pilot is set up (ANTHROPIC_API_KEY), with these commands and the room query as its tools; changes on the ambient scene go through the existing approval card, or a 'let the companion change the ambient scene' setting that auto-approves only ambient-piece commands (never during a running show unless the room switch is On Now). The companion speaks the result in a bubble on the wall.
4. The companion is visible and listening on the ambient screen (between shows / On Now), respecting pause_during_show and dead zones.
Done: deterministic tests with a fake STT and a fake Claude client: 'remove the clock' removes the clock piece in one undo step; 'put the globe on surface 2' and 'on the shelf' (nickname) add a Globe piece to the right surface with no camera; an ambiguous phrase asks back; nothing changes during a running show; the companion shows on the ambient wall.
