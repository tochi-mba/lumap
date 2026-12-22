---
id: art-clock-thumbnails-and-content-presets
title: The art clocks in the content library and the doc screenshots
status: later
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/content_widgets.rs, docs/images]
depends: []
added: 2026-12-14
---
Folded into docs-screenshots-five-workspaces: see there


Rerun the ignored `render_doc_screenshots` UI test (DX12 locally) so `docs/images` shows the art clocks: the four art faces (Word clock, Split flap clock, Sun horizon clock, Bauhaus clock) are now Content Library widget presets (`WidgetPreset` in `crates/lumap-app/src/editor/panels/steps/content_widgets.rs`), but no committed doc screenshot shows them. Done: the regenerated images are committed and at least one shows an art clock tile or an art clock on the wall.

Note (2026-12-14, todos-batch-10): The presets, thumbnails and tests exist, and render_doc_screenshots now saves docs/images/steps/library-widgets.png (batch 10). Left: run that ignored test on a GPU and commit the images.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `WidgetPreset` is in
`crates/lumap-app/src/editor/panels/steps/content_widgets.rs`; the ignored test is
`render_doc_screenshots` in `crates/lumap-app/src/editor/ui_tests/mod.rs`.
`docs/images/steps/` holds five pictures today and no `library-widgets.png`.

What is left is one run on a computer with a GPU (DX12 on Windows, or lavapipe with
`WGPU_BACKEND=vulkan` here: try that first), then look at the picture and commit it. An
agent that cannot run it leaves the task and says "not run".

Done looks like: `docs/images/steps/library-widgets.png` is committed, somebody looked at it
and an art clock tile can be read in it, and the guide page that shows the Library's widgets
(`docs/design/clocks.md` or `docs/design/widgets.md`) uses it with alt text.

UI/UX: no change in the app. In the picture: the tiles' names must be readable at the size
the site shows it; if they are not, crop to the widgets row.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U4: what is left here (run the ignored render_doc_screenshots test on a GPU and commit the images, with an art clock in one) is item 1 of docs-screenshots-five-workspaces. Parked, not deleted.
