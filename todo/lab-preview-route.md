---
id: lab-preview-route
title: POST /lab/preview shows a picture, photographs it and clears it in one call
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/photo.rs]
depends: []
added: 2026-12-08
---
Several clients on one rig (designer agents) share it through a lock file, because a pattern
one leaves up ruins another's photo. `POST /lab/preview {"projector", "png", "seconds"}`
would show the picture, let it settle, photograph it (the lab photo's care: median, no
signs), clear it and answer the photo, queued one at a time, so no client needs the lock.

Done: route and app tests, docs/lab.md.
