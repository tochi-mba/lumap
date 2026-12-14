---
id: remote-pause-scrub
title: Pause, resume and scrub the show from the phone remote
status: open
priority: 3
area: control
files: [crates/lumap-control/assets/remote.js, crates/lumap-control/src/web/roles.rs]
depends: []
added: 2026-12-14
---
The editor now has /cue/pause, /cue/resume and /cue/seek <seconds> (session state/control.rs) and a Pause show button with a Show position bar on the safety bus. The phone remote has GO and Back but no pause or scrub. Add a Pause/Resume toggle and a position bar to remote.html for the operator role, sent as those OSC-style patches, with the paused state in wire.rs. Done: remote tests that pause, resume and seek a running show.
