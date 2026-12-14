---
id: colour-picker-copy-button-glyph
title: The colour picker's copy button shows a box: give it a glyph the fonts have
status: open
priority: 3
area: app
files: [crates/lumap-app/src/theme.rs]
depends: []
added: 2026-12-14
---
egui's colour picker draws its copy button with a clipboard emoji (U+1F4CB) that neither egui's bundled fonts nor Inter hold, so every colour picker in lumap shows an empty box there (found when a UI test with the panic-on-missing-glyph policy opened one, PR 49). Either add a small font that holds that one glyph as a fallback in theme::fonts(), or hide the button. Done: the UI test a_colour_buttons_menu_resets_all_four_parts... no longer needs to set MissingGlyphPolicy::Tofu.
