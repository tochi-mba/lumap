---
id: ambient-live-edits-survive-restart
title: Ambient edits made live survive a restart
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/state/ambient.rs, crates/lumap-app/src/editor/state/keep.rs]
depends: []
added: 2026-12-08
---
edit_ambient while live writes only the autosave, and 'lumap show --start-up' does not recover an autosave (nobody is there to answer), so a clock or piece added to the ambient scene while live is lost when the computer restarts. Write the ambient scene and its ambient-* sources into the show file the way keep.rs write_kept does for /output values. Done: a headless test that an ambient piece put while live is in the show file after a settle, and the manual's 'While live' line says so.
