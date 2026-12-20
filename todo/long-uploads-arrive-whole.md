---
id: long-uploads-arrive-whole
title: A film longer than five seconds uploads whole
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/intake.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (remote). An upload that takes longer than five seconds is always cut off (intake.rs 150-166, 276-284, 335-347; batch7_routes.rs 244-303; photo_upload.rs 480-541) while the guide promises 250 MB films. Move the deadline while bytes arrive, on a thread of its own. Also: Keep in room keeps a cast file that lives in the temp folder (cast.rs 23-27, 435-439; session cast.rs 194-207): copy it beside the room file when kept.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md if a person would notice.
