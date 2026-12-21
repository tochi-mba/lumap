---
id: delete-reaches-the-extra-tables
title: Deleting a wall, source or cue clears the feature tables that named it
status: open
priority: 2
area: core
files: [crates/lumap-core/src/project/rewrite_extra.rs]
depends: []
added: 2026-12-21
---
Left from rename-reaches-the-extra-tables (2026-12-21). A rename now reaches the tables kept in project.extra (cast rules, path light, sketchpad, wall buttons, sound loops, snow domes, shortcuts, saved atmospheres, held rules), but deleting an id still leaves them naming it. Nested source kinds inside saved atmospheres and held snapshots are only rewritten for room, paint, room_edges, room_view and illusion.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
