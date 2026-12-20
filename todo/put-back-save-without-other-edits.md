---
id: put-back-save-without-other-edits
title: Putting a bumped projector back does not save the person's other edits
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/put_back.rs]
depends: []
added: 2026-12-20
---
After a repair a show that has a file is saved at once so the scan on disk and the surfaces agree when it is reopened. That also writes every other unsaved edit. Write only what the repair changed, or keep the carried scan pending until the next save and say so. Also make the carried scan follow Undo for a camera-only repair.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
