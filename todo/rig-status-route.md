---
id: rig-status-route
title: GET /lab/rig: who holds the rig, camera state and freshness
status: open
priority: 3
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs]
depends: []
added: 2026-12-08
---
Several clients share one rig. A route saying who holds it (the camera hold, a running scan
or check, recording), the camera's state and how fresh its last frame is, and when it frees.
Clients should re-read the session file after a 401.

Done: route test, docs/lab.md.
