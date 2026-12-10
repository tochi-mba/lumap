---
id: ui-shortcuts-and-modal-bugs
title: Fix shortcuts firing on Start page, broken Show Mode help, modal Esc/Enter handling, and cheat-sheet drift
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-10
---
Block editor shortcuts while panels.home or blocking modals (pending, golive, save_mapping_open) are open and stop F10 from firing while typing. Render the ?/F1 shortcuts dialog inside Show Mode instead of leaving help=true hidden until exit. Wire modal.should_close(), Escape, Enter submit, and autofocus on Unsaved changes and Save room spot, and pass editor.project.name from Menu Room mappings into open_save_mapping. Upgrade Recover autosave to a proper Modal with timestamps and primary_button, add ScrollArea to Keyboard shortcuts, and sync SHORTCUTS and controllers::KEYS with actual bindings (A, Ctrl+Shift+Z/S, F1, Backspace, R, Game Mode keys). Done when shortcuts respect modal/home/typing focus and every dialog closes and submits predictably.
