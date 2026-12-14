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
The four art clock faces (Words, Split flap, Sun horizon, Bauhaus) are in the Ambient piece menu and the Clock face combo, but not in the content library's widget presets (WidgetPreset, whose count a UI test pins at 16), and no doc screenshot shows them. Add presets with a good colour and glow for each (Split flap and Bauhaus wide on a shelf), update the count test, and rerun render_doc_screenshots. Done: each face can be dropped from the library and docs/images shows one.
