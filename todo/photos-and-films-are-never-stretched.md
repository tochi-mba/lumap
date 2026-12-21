---
id: photos-and-films-are-never-stretched
title: A photo or film fills its surface without being stretched
status: open
priority: 1
area: render
files: [crates/lumap-render/src/scene.rs]
depends: []
added: 2026-12-21
---
Every photo, film, GIF and window is stretched to the surface's shape: scene.rs passes the crop as it is, so faces are squashed. Add an optional fit on the surface (none means stretch, so old shows and goldens stay as they are): Fill for new photos and films, with a focus point above the middle; Whole picture for screens, Spout and cameras, never cropped; a panorama pans slowly. Then a slow move for stills and a crossfade when one replaces another, and premultiplied alpha. Oracle and shader together. The numbers and maths are in library-audit-media-2026-12-21.md in the session notes (audit of 2026-12-21: 2 out of 5).

## Docs & ADRs to update

docs/design/media.md and the project format page.
