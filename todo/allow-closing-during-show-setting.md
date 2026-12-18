---
id: allow-closing-during-show-setting
title: Add setting to allow closing during a live show and replace silent close block with clear modal
status: open
priority: 1
area: app
files: [crates/lumap-session/src/settings.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/dialogs.rs]
depends: []
added: 2026-12-18
---

Today closing the window while a live show is running hits `LumapApp::hold_close_of_a_live_show` (`crates/lumap-app/src/editor/mod.rs:760`), which cancels the close and only puts `"The show is running. Close again to stop it."` in the status bar with no visible dialog and no setting to opt out. Users trying to close lumap feel like the window is stuck and cannot close it.

What to build:
1. Add `pub allow_close_during_show: bool` (default `false`) to `Settings` (`crates/lumap-session/src/settings.rs`) with `#[serde(default)]` for backwards compatibility.
2. Expose a clear switch in Settings (`"Allow closing while a show is running"` with helper text `"When off, lumap asks before closing during a live show."`).
3. Update `LumapApp::hold_close_of_a_live_show`:
   - When `self.settings.allow_close_during_show` is `true`, closing during a live show proceeds straight to `handle_close_request` (never blocked).
   - When `false`, instead of silently swallowing the close with only a status-bar string, open a clear confirmation modal (`"A show is running"`) offering **"Stop show & close"** and **"Keep running"**, plus a checkbox `"Don't ask again while a show is running"` that saves `allow_close_during_show = true`. Keep double-press close working as a keyboard/fast-exit shortcut too.
   - Ensure unsaved-changes prompting (`handle_close_request`) still runs cleanly after the user agrees to stop & close.
4. Add unit + UI tests verifying:
   - `allow_close_during_show = true` closes cleanly without blocking during Show Mode.
   - `allow_close_during_show = false` opens the confirmation modal, **"Keep running"** keeps the show alive, **"Stop show & close"** closes cleanly (and checking `"Don't ask again while a show is running"` persists `true`).

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/show-mode.md` -- document the live-show close confirmation and Settings toggle.
  - `docs/get-started/window.md` -- mention window close behavior and Settings option.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
