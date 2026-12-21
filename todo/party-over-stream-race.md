---
id: party-over-stream-race
title: A guest stream that opens during Party's over is ended too
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/stream.rs]
depends: []
added: 2026-12-21
---
A guest stream that opens between its token check and its guard being built, while Party's over happens, keeps streaming (its token is dead for every other request). Pass the party count through resolve_caller.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
