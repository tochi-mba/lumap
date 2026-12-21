---
id: no-error-picture-on-the-wall
title: A missing file never puts the magenta error picture on the wall
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/source_set.rs]
depends: []
added: 2026-12-21
---
A missing or broken file is a full-brightness magenta checker on the wall, in a show too (source_set.rs, late.rs). Keep the last good picture; with none, draw nothing. Magenta stays in the editor and the tile, with the reason. The numbers and maths are in library-audit-media-2026-12-21.md in the session notes (audit of 2026-12-21: 2 out of 5).

## Docs & ADRs to update

docs/design/media.md and docs/perform/go-live.md.
