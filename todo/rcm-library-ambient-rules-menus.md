---
id: rcm-library-ambient-rules-menus
title: Add right-click context menus across Content Library, Surface Masks/Pins, Ambient pieces, Room Lamp, and IFTTT rules
status: open
priority: 2
area: content
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_drop.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs]
depends: []
added: 2026-12-13
---
Make every asset tile, mask/pin row, ambient scene element, room lamp, and IFTTT automation rule right-click-ready.

What & Why:
- Currently only `Project Media` tiles (`Tile::Source`) have a partial right-click menu (`source_menu`), leaving `Looks`, `Widgets`, `Room FX`, `Creatures & 3D`, `Camera`, Surface `Masks & Pins` lists, Ambient `Pieces`/`Lamp`, and `Rules` rows without context menus.

Changes:
1. Content Library tiles (`content.rs`, `content_drop.rs`): right-click any Look, Widget, Room FX, Creature/3D Illusion, Pattern, or Source tile:
   - `Apply to selected surface(s)`, `Apply to all surfaces on projector`, `Apply across WHOLE ROOM` (for Room FX/Paint), `Add to Ambient scene`, `Inspect settings...`, plus for file sources: `Make unique`, `Relink file...`, `Open containing folder`, `Remove from show`.
2. Surface `Masks & Pins` tab (`map_inspector.rs`):
   - Mask row RCM: `Toggle subtract / show-inside`, `Duplicate mask`, `Reset feather (3%)`, `Delete mask`.
   - Pin row RCM: `Jump to pin`, `Rename...`, `Unpin`.
3. Ambient & Rules (`ambient.rs`, `ambient_inspectors.rs`):
   - Ambient piece RCM: `Preview piece now`, `Edit piece...`, `Duplicate`, `Toggle enabled`, `Remove from ambient`.
   - Room Lamp RCM: presets (`Warm 2700K`, `Cool Daylight`, `Neon Cyan`, `Extinguish`), `Sync with scene`, `Test rumble + flash`.
   - IFTTT Rule row RCM: `Test fire rule now`, `Enable / disable`, `Duplicate rule`, `Delete rule`.

Done looks like:
- `egui_kittest` tests confirm RCM on library Look/Room tiles applies content cleanly, mask/pin RCM mutates/deletes in 1 undo step, and Ambient piece + IFTTT rule RCMs trigger/toggle/remove cleanly.
