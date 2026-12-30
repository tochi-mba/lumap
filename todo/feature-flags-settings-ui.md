---
id: feature-flags-settings-ui
title: Add Features tab in Menu > Settings... with search, grouping, and badges
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/dialogs.rs]
depends: [feature-flags-runtime-gating]
added: 2026-12-30
---
Add a **Features** tab/section in **Menu > Settings...** exposing the `FeatureFlags` registry:
- Search/filter box and category groups
- Toggle per flag with plain-English description
- Build-availability badge (for example unavailable when compiled without `spout` or `hands`)
- Restart banner when a `requires_restart` flag is changed
- Cautious default and show-mode lock indicators
- **Reset to defaults** action

Give every interactive widget an accessible ASCII label so `egui_kittest` and screen readers can
drive it cleanly.

Done looks like:
- `egui_kittest` UI tests cover searching, toggling, restart banner, show-mode lock disabled state,
  unavailable feature badge, and **Reset to defaults**.

## Docs & ADRs to update

- User documentation pages: coordinate exact on-screen labels with `feature-flags-cli-lab-and-docs`.
- UI copy, glossary & validation: run `cargo xtask check-docs` and update `docs/terms.json` or
  `docs/ordinary-names.txt` if new bold labels are introduced.
- Architecture Decision Record (ADR / Plans): N/A (UI layer over `feature-flags-registry-and-settings`).
- Implementer note: keep button labels unique and ASCII-only.
