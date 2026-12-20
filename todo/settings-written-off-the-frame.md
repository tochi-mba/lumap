---
id: settings-written-off-the-frame
title: Settings and last night are not written with fsync on the frame thread
status: open
priority: 3
area: app
files: [crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-20
---
Settings (and last-night.toml) are written with fsync on the frame thread on every Co-Pilot cost event (editor/copilot.rs 107-121, editor/mod.rs 590, settings.rs 692-728). Move them to the writer thread planned in files-written-off-the-draw-thread.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
