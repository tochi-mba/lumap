---
id: shortcuts-escape-hands-focus-back-safely
title: Escape on a sheet can freeze lumap when a field had the keyboard before it
status: open
priority: 1
area: ui
files: []
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22, not reproduced. In crates/lumap-app/src/editor/shortcuts.rs, handle_shortcuts, the closure restore_focus calls ctx.memory_mut inside ctx.data_mut. Both take egui's one write lock (egui 0.37 context.rs, data_mut and memory_mut), which is not re-entrant, so when a widget had the keyboard before the sheet opened, Escape waits for itself. Read the id inside data_mut, then ask for the focus after it returns, as the branch above it does. Done: a UI test that focuses a text field, opens Settings, presses Escape and goes on.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
