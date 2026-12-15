---
id: screen-reader-and-text-size
title: Windows' screen reader can read lumap, and the text can be made bigger
status: open
priority: 1
area: ui
files: [Cargo.toml, crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-15
---
What is wrong: **A screen reader gets nothing from lumap.** Every control has a name, and the
tests and the lab read them. But `Cargo.toml:49` turns eframe's default features off and does not
turn `accesskit` back on, and `Cargo.lock` has no `accesskit_winit`, the part that hands the names
to Windows. The changelog's "every control has an accessible name" is true inside the tests only.
*Fix:* this task.

The plan: lumap can be read and be bigger.

What: Narrator reads the app, and text size is a setting. Why: names that already exist start
working, and a scaled laptop or a dark room is easier to read. How: add `"accesskit"` to eframe's
features. Add **Text size: normal, large, larger** to Settings and to the welcome page's footer,
using `set_zoom_factor`, and keep it. Raise the grey slightly (to about 150, 158, 148), the small
size to 12, buttons to 24 high. An `xtask` check fails if `accesskit_winit` leaves `Cargo.lock`.
Files: `Cargo.toml`, `lumap-app/src/theme.rs`, `panels/settings.rs`, `xtask`. Needs: nothing. The
added crates are MIT or Apache. Risk and fallback: the zoom must not change projector windows:
check `outputs.rs:253, 480` and cover it with a test. Names are only worked out while a reader is
running. Done when: Narrator says "Go live, button" on a real machine; a picture test at 125 % and
large text shows nothing cut off. Size: small. Value 3. Sure 5.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
