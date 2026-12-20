---
id: photo-open-in-background-on-show-load
title: A show with many big photos opens without a pause
status: open
priority: 3
area: media
files: [crates/lumap-sources/src/still.rs]
depends: []
added: 2026-12-20
---
A photo added during a show decodes on a thread (still.rs), but the first open of a show (session state/mod.rs, SourceSet::open_with) still decodes photos and probes films on the calling thread. Open the editor's sources in the background while SourceSet::open stays synchronous for headless renders and goldens. Also check that the content thread's mirror keeps asking for a photo that is still decoding. Done when a test opens a show with a slow fake photo and frames go on.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
