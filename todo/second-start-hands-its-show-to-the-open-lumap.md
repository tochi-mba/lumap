---
id: second-start-hands-its-show-to-the-open-lumap
title: A second start hands its show file to the lumap that is open
status: open
priority: 2
area: app
files: [crates/lumap-app/src/one_lumap.rs]
depends: []
added: 2026-12-21
---
Left from one-lumap-at-a-time (2026-12-21). Double-clicking a .lumap.toml while lumap is open now shows a message and closes. Hand the file to the open lumap and bring its window forward: needs the two processes to talk (a local pipe or socket beside lumap.lock), with platform code only in the allowed places.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
