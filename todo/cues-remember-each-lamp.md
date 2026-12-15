---
id: cues-remember-each-lamp
title: A cue remembers each lamp's own colour and brightness
status: open
priority: 3
area: game
files: [crates/lumap-core/src/cues.rs, crates/lumap-core/src/project/params.rs, crates/lumap-core/src/game/lamps.rs]
depends: []
added: 2026-12-15
---
A cue keeps the room's light (/lightbar/r, g, b and brightness, cues.rs snapshot) but nothing of a
lamp with a colour of its own (/game/lamp/<number>/rgb, /brightness, /follow). So a cue that turns
the room red leaves the blue lamp on the shelf blue, and a show cannot fade one lamp.

Wanted: the snapshot takes every lamp's colour, whether it follows the room, and its brightness; a
crossfade moves them as it moves the light bar; a cue made before a lamp was added leaves that
lamp alone. Where a lamp stands, and which controller it is, never belong to a cue.

Done when a test fades one lamp from blue to red while another follows the room, and an old show's
cues load and play as before.
