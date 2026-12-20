---
id: settings-keep-the-good-keys
title: One unreadable setting loses only itself
status: open
priority: 3
area: app
files: [crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-20
---
One unreadable value sets the whole settings file aside (recent shows, ports, recorder, limits all reset) and a second failure overwrites the first .bad (settings.rs 744-767, 713-721). Drop only the bad keys, say which, and number the set-aside files.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
