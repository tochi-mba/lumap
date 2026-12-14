---
id: status-tile-alert-flash-switch
title: A switch for the room lamp's flash on a Status tile alert, and its colour
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/lamp_glow.rs, crates/lumap-core/src/haptics/mod.rs]
depends: []
added: 2026-12-14
---
Editor::flash_on_tile_alert (lamp_glow.rs) flashes the controller lamp white for 0.9 s whenever any Status tiles widget on the wall turns a badge to something needs_eyes() calls loud (open, on, alert, leak...). It cannot be turned off, and 'on' counts as loud, so a tile like 'Lamp: On' flashes every time a light is switched on. Do: a LightbarConfig field (serde default true, no schema bump) 'flash on tile alerts' with a parameter address /lightbar/tile_alert and a checkbox beside 'Feel each breath' in lamp_ui.rs; optionally the flash takes the lamp's ambient shade. Done: the session test in lamp_glow.rs extended for the switch off, the address round-trips through get_param/apply_patch, and a UI test clicks the checkbox.
