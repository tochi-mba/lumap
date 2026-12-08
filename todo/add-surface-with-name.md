---
id: add-surface-with-name
title: add_surface takes a name and corners; surfaces can be renamed
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/act.rs]
depends: []
added: 2026-12-08
---
Adding one clock in a new place took leave_live, add_surface (always named "surface"),
set_corners, put, save, go_live. Let `{"do": "add_surface"}` take `name` and `corners`, add a
rename action, and allow both while live where the show is not running.

Done: wire tests, app tests, docs/lab.md.
