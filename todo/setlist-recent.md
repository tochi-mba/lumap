---
id: setlist-recent
title: Remember the last setlist and reopen it with the show computer
status: open
priority: 3
area: show
files: [crates/lumap-session/src/settings.rs, crates/lumap-app/src/editor/setlist.rs]
depends: []
added: 2026-12-14
---
Setlists save and open as .lumap-setlist.toml (editor/setlist.rs), but the Show playlist starts empty each launch. Keep the last saved or opened setlist's path in settings and offer it on the Show playlist card and in LIVE LOCK's Setlist section (Open last setlist). Done: a settings round-trip test and a UI test that reopens it.
