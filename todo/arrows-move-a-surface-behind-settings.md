---
id: arrows-move-a-surface-behind-settings
title: Editor: arrow keys move the chosen surface behind Settings, Keyboard shortcuts and other plain windows
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/dialogs.rs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22, not run. Take it once part 1 of editor-arrows-move-what-you-clicked is merged (docs/plans/untested/); the rest of that task is not needed. Redesign ambient layout is in active_modal too. Since the arrow keys move a chosen surface with no corner clicked, they do it behind windows that are not modal. arrows() in handles.rs stops for an open menu (egui Popup) and for an egui Modal, but Settings (panels/settings.rs, settings_window) and Keyboard shortcuts (panels/dialogs.rs) are plain egui::Window. LumapApp::active_modal in shortcuts.rs already counts both as modal and holds back B, F10 and the rest, so the arrows are the only keys that get through. Someone who presses Down to scroll the shortcut list moves the surface on the wall by a pixel each time. The other plain windows (It looks wrong, Redesign ambient layout, Review surface positions, Alignment check, Web page on the wall, Simulated Wall) need a decision each: some are used beside the canvas on purpose. UI/UX: with Settings or Keyboard shortcuts open the arrows move nothing on the canvas; closing it gives them back; no new control or words. Done: the canvas asks the same question as handle_shortcuts (one rule, not a second list), and a UI test opens each of the two with a surface chosen, presses an arrow, sees no move and no undo step, closes it, presses again and sees one pixel.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
