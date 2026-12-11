---
id: phone-remote-lamp
title: Expose Room Lamp colour wheel, brightness, mode, and effect controls in the Phone Remote
status: open
priority: 3
area: control
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-core/src/haptics.rs, crates/lumap-app/src/editor/state/control.rs]
depends: []
added: 2026-12-09
---
Add a compact Room Lamp section in the browser phone remote allowing the user to pick lamp colour swatches, drag brightness (/lightbar/brightness), switch lamp modes (/lightbar/mode), and pick effects (/lightbar/effect) from any phone on the LAN. Done: mobile UI controls round-trip through ParamPatch and respect blackout.
