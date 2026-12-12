---
id: overhaul-p6-wall-residents-companion
title: Unify Wall Residents (Mote Pet + 4-tab Companion Studio wiring AvatarRig, Voice STT & full MCP)
status: open
priority: 3
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-app/src/editor/state/companion.rs, crates/lumap-app/src/editor/state/companion_mic.rs, crates/lumap-core/src/companion/rig.rs, crates/lumap-core/src/companion/safe_map.rs, crates/lumap-core/src/pet.rs, crates/lumap-control/src/mcp.rs]
depends: [overhaul-p3-unified-asset-browser, overhaul-p2-five-workspace-shell]
added: 2026-12-12
---
Connect orphaned Pet/Companion rigging & voice features and replace the 964-line settings wall with a cohesive studio.

What & Why:
- `SourceKind::Pet` has 0 GUI creation paths, hides `scale`/`color`/canvas waypoints, and doesn't roam ledges autonomously; `companion_ui.rs` (964 lines) dumps ~45 unprogressive controls into Step 4; `AvatarRig` (`rig.rs`) and `CompanionMicConfig` PTT/wake-word (`companion_mic.rs`) have 0 GUI controls; MCP HTTP server & tool coverage (`set_avatar_rig`, `set_vision`, `set_surface_policy`, `dead_zones`) are hidden behind a separate Control -> Phone Remote trip; `SafeMap` uses AABB rects instead of true quad/Bezier polygons.

Changes:
1. Unify Mote Pet and AI Companion under `Wall Residents (Creatures)` in `Design` & `Interactive`, adding Mote autonomous ledge-roaming, canvas waypoint handles, `SafeMap`/Rules support, plus full `pet_or_illusion_controls`.
2. Reorganize Companion Studio into 4 progressive sub-tabs (unaffected by canvas selection): **Appearance & Rig** (wiring `SpriteSheetRig`/`LayeredRig`), **Presence & Boundaries** (polygon `SafeMap` + Simple/Studio threshold modes), **Voice & Senses** (wiring `CompanionMicConfig` PTT/wake-word + 3 privacy tiers), and **Connect AI (MCP & SDK)** (inline API/MCP server toggle, Claude/Cursor JSON copy, complete MCP tools & rig SDK export).

Done looks like:
- Tests creating Mote Pet & 3D Illusion from GUI, dragging Mote waypoints, toggling `AvatarRig` & `CompanionMicHub::set_push_to_talk`, and exercising the expanded Companion MCP toolset.
