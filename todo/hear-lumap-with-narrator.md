---
id: hear-lumap-with-narrator
title: Listen to lumap with Narrator on Windows
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/shell.rs]
depends: []
added: 2026-12-15
---
The names of the controls reach the system's screen reader since 2026-12-15 (eframe's accesskit feature). Nobody has listened yet: start Narrator, Tab through the top bar, the go-live sheet and Settings, and check it says 'Go live, button'. Note what is read twice, not at all or in the wrong order, and check the editor's frame time with Narrator running. Regenerate docs/images with render_doc_screenshots too: grey and small text changed. Done: the list of what was wrong is fixed or on the list.
