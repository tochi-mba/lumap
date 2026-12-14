---
id: remote-style-pack-list-from-the-core
title: The phone remote's style pack menu lists every pack the core has
status: open
priority: 3
area: control
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/src/web/wire.rs]
depends: []
added: 2026-12-14
---
The Room page's style pack <select> in remote.html is a hand-written list of the first six packs, so Horology, Cinema and Synthwave (added with the art clocks) cannot be picked from the phone, though /api accepts them (StylePack::parse). Send the packs' names and labels in the wire state (or a small JSON route) and build the options from it, so a new pack shows up without touching the page. Done: the remote lists all of StylePack::ALL, tested in tests/remote/.
