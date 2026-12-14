---
id: looks-that-move-with-music
title: Built-in looks that move with the music, with a badge on their library tile
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/looks.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_previews.rs]
depends: []
added: 2026-12-14
---
Generators can move with the music (audio_reactive, the inspector's "Move with the music" box in panels/source_settings.rs), but no built-in look in lumap-core looks.rs (LOOKS) turns it on, so someone picking a look for a party has to find the box per source, and the library tile cannot say which looks dance. Give two or three looks whose generators suit it (a plasma, a pulse) audio_reactive: true, and draw a small signal-coloured note badge on their tile in content_previews::tile_response (with the tile's hover text saying it moves with the music). Done: those looks place reactive generators, their tiles show the badge, a UI test in ui_tests/content_tests.rs finds the badge's hover text on one and not on a still look.
