---
id: engines-get-the-layout-on-hello
title: An engine that says hello gets the layout again
status: open
priority: 3
area: game
files: [crates/lumap-session/src/stage_kit/mod.rs]
depends: []
added: 2026-12-22
---
An engine started after lumap does not know the surfaces until something changes. Send the layout when it says hello.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
