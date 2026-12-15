---
id: autosave-not-offered-after-clean-close
title: Opening lumap, touching nothing and closing it leaves no autosave to recover
status: open
priority: 2
area: app
files: [crates/lumap-session/src/autosave.rs, crates/lumap-app/src/editor/panels/dialogs.rs]
depends: []
added: 2026-12-15
---
Seen on the rig with the installed 0.14.0: start lumap from the Start menu, change nothing, close it, start it again: 'Recover autosave?' appears (draft.lumap.toml.autosave in the settings folder). A person who did nothing is asked to choose between Recover and Discard, and Discard reads as losing work. Done: an untouched show writes no autosave, a clean close removes the one it wrote, the dialog only appears after a crash or a kill with unsaved edits, and a test covers open, close, open.
