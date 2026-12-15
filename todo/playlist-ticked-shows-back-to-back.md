---
id: playlist-ticked-shows-back-to-back
title: Two ticked shows in a row in a playlist are both recorded
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/playlist.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/ui_tests/record_tests.rs]
depends: []
added: 2026-12-15
---
Read in the source, not seen on the rig: apply_playlist_command (editor/playlist.rs) stops the film of one show and at once asks to start the next one's, but record_ask (editor/record/app.rs) starts only when the recorder is not active, and a film that is still finishing (its tail, up to a few seconds, then the music laid under it) counts as active. So with a short gap the second ticked show is not recorded and nothing says so. Do: remember that a start is wanted and make it when the recorder is free, and say so in the status line if the show ends first. Done: a test plays two ticked shows with no gap between them and gets two films, each named after its show.

Note (2026-12-15, todos/app-ui): The same happens outside a playlist: a show that goes live while the film before it is still finishing is not recorded under Every live show, and nothing says so.
