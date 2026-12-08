---
id: slow-daylight-scan
title: A slow whole-room scan for daylit rooms
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/scan/session.rs, crates/lumap-app/src/editor/lab/closeup.rs]
depends: []
added: 2026-12-08
---
Pale paint by day reads black 170 and white 176, which the normal scan cannot read. Offer a
slow scan when the framing check finds the picture washed out: full-brightness stripes, each
photo the median of 7 frames 1.8 s after it goes up, a floor of 3 levels (the slow close-up's
settings). `POST /lab/scan {"slow": true}` too. session.rs is near 1000 lines: new module.

Done: session tests for the slow path, a route test, docs, CHANGELOG.
