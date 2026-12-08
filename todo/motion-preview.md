---
id: motion-preview
title: Preview a clip: show it for a few seconds and get several photos
status: open
priority: 3
area: lab
files: [crates/lumap-app/src/editor/lab/photo.rs]
depends: [fresh-photos-or-an-error]
added: 2026-12-08
---
Stills miss aliasing and timing. `POST /lab/preview_clip {"projector", "source", "seconds"}`
plays it and answers 3 to 5 fresh photos spread over the time.

Done: tests with a fake camera, docs/lab.md.
