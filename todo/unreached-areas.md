---
id: unreached-areas
title: Publish the camera pixels no projector reaches, and what blocks them
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/scan/data.rs, crates/lumap-app/src/editor/lab/images.rs]
depends: []
added: 2026-12-08
---
Every designer put a shadow band inside a fitted panel when it was really just beside it,
shadowed by an open door's edge. The scan knows which camera pixels no projector pixel reaches
(white minus black about 0). Save an unreached mask and the occluding edges per scan
(`/lab/scan/<id>/unreached.png`), give each surface a plain field ("light blocked beside its
left edge by a nearer object") and show it in the Map step.

Done: vision and app tests, docs.
