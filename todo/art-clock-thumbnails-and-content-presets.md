---
id: art-clock-thumbnails-and-content-presets
title: The art clocks in the content library and the doc screenshots
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/content_widgets.rs, docs/images]
depends: []
added: 2026-12-14
---

Rerun the ignored `render_doc_screenshots` UI test (DX12 locally) so `docs/images` shows the art clocks: the four art faces (Word clock, Split flap clock, Sun horizon clock, Bauhaus clock) are now Content Library widget presets (`WidgetPreset` in `crates/lumap-app/src/editor/panels/steps/content_widgets.rs`), but no committed doc screenshot shows them. Done: the regenerated images are committed and at least one shows an art clock tile or an art clock on the wall.

Note (2026-12-14, todos-batch-10): The presets, thumbnails and tests exist, and render_doc_screenshots now saves docs/images/steps/library-widgets.png (batch 10). Left: run that ignored test on a GPU and commit the images.

## Docs & ADRs to update

- User documentation pages:
  - `docs/images` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
