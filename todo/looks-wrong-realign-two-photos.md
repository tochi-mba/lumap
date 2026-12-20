---
id: looks-wrong-realign-two-photos
title: Realign from the scan panel and from It looks wrong tries the two-photo put-back first
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/put_back.rs]
depends: []
added: 2026-12-20
---
The moved-projector bar, the go-live check, the live screen and the phone now put a bumped projector back from two photos. Kind::Realign started from the scan panel and the It looks wrong path still run a full scan. Route them to the put-back first and fall back to the scan only on the verdict Scan again. Also: when only one object moved, the verdict names the face but changes nothing; offer a close-up refit of just that surface from the same photos.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
