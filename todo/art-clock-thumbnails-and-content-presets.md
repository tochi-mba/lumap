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
