---
id: games-pause-button-on-the-phone
title: Phone: a Pause button on the Game page
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/src/web/roles.rs]
depends: [games-pause-restart-and-blackout]
added: 2026-12-22
---
Split from games-pause-restart-and-blackout, 2026-12-22. /game/pause and /game/resume exist (control_room_ext.rs), and a Full remote may already send them through the parameter route; the page has no button for it, and a Guest or Game link may not send them. Wanted: Pause and Resume on the Game page for everybody who has a seat, the page saying that the game is paused and who paused it, and Restart there as a hold always, not only once there is a score. The wall names a phone player who paused as it names a controller (PausedBy in game_pause.rs has only Remote for now). Done: a page test in tests/remote, a role test, and a session test that a seated phone pauses.

## Docs & ADRs to update

- docs/interactive/phone-remote.md and docs/interactive/players.md.

Note (2026-12-22, crew4-reader): Second reading: this one matters more than a button. After a blackout a round stays paused until somebody resumes, and players on phones alone have no way to: only the computer, OSC or a Full link can. Build it before a party on phones uses the blackout.
