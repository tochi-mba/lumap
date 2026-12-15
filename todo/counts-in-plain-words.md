---
id: counts-in-plain-words
title: Counts say 1 projector and 2 projectors, never projector(s)
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-session/src/state/selection.rs, crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-15
---
The start page now counts in words (panels/start.rs projectors), but some 30 other status lines, undo names and panel texts still say 'surface(s)', 'projector(s)', 'display(s) detected' or 'piece(s) of content' (grep for '(s)' in crates). It is what a first-time user reads in the status bar all day. Do: one small count(n, word) helper in lumap-core, used by all of them, the command line's output included. Done: no text a person reads has '(s)' in it, and a test or an xtask check greps the sources so it stays so.
