---
id: breath-pacer-hours-and-lamp-hint
title: Lamp follows a Breath pacer only while that pacer is really shown, and says so
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/lamp_glow.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs]
depends: []
added: 2026-12-14
---
Editor::wall_breath_pace (lamp_glow.rs) takes the first Breath pacer among the enabled ambient scene's visible pieces and the visible surfaces, but ignores a piece's hours (Piece::shows_at_with_sun) and whether the ambient scene is on the wall right now, so a pacer kept for the evening sets the lamp's Paced breath rhythm all day. Also the lamp's Paced breath chip in lamp_ui.rs gives no hint that it follows the pacer: a person sees the lamp breathe 4-7-8 with no reason shown. Do: filter pieces by the current hour with today's solar parts (as ambient_pieces_at_with_sun does), and under the Paced breath chip show 'Following the Breath pacer (coherent)' or 'Its own 5.5 s breath'. Done: a session test where a pacer piece with evening hours does not set the rhythm at noon, and a UI test that finds the hint label.
