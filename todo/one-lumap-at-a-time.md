---
id: one-lumap-at-a-time
title: A second lumap says one is already open instead of fighting it
status: open
priority: 2
area: app
files: [crates/lumap-app/src/main.rs]
depends: []
added: 2026-12-20
---
No single-instance guard: sign-in auto-start plus a manual open gives two lumaps fighting for the projector, the ports, autosave, last-night.toml and settings (last writer wins). Hold a lock file or a named mutex in editor::run, through the platform modules, and tell the person.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
