---
id: ui-command-palette
title: Add global Ctrl+K command palette to jump to any tool, panel, surface, cue, or saved spot
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-10
---
Add a keyboard-driven Ctrl+K command palette modal with fuzzy search over steps, Step 4 cards (Ambient, AI Companion, Automations, Game Mode, Room Lamp, Phone Remote), canvas overlays, surfaces, cues, saved room spots, and actions (Scan, Align check, Settings, Go live). Done when any feature or entity in lumap is reachable in 2 keystrokes from anywhere in the editor.
