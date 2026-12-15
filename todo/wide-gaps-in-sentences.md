---
id: wide-gaps-in-sentences
title: No sentence on the screen has a wide gap in the middle
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, xtask/src/main.rs]
depends: []
added: 2026-12-15
---
Some texts were joined from two source lines without the backslash at the line's end, so the
indentation is in the sentence: 'they come                  back when it ends'. The scan results
are fixed. Left (2026-12-15): crates/lumap-app/src/editor/live.rs:264,
panels/scan/studio.rs:218, 223, 231, 246 and 261, panels/scan/walkaround_ui.rs:227 and
panels/steps/map_actions.rs:22.

Wanted: those fixed, and cargo xtask check-docs (or a check beside it) refusing a string literal
under crates/ with three or more spaces between two words, tests and code samples left out, so it
does not come back.
