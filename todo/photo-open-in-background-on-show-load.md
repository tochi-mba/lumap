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

## Checked against the bar (2026-12-22)

What the person meets today: opening a show with many large photos holds the window (and, on a
reload during a show, the wall) still for seconds, with nothing saying why.

Where it lives (seen by grep, 2026-12-22): the threaded decode is
`StillSource::open_background` in `crates/lumap-sources/src/still.rs` (24). `SourceSet::open_with`
was not found by grep for `fn open_with` (the name has moved): find the set's opener under
`crates/lumap-sources/src/` and the call in `crates/lumap-session/src/state/mod.rs` before
starting.

UI/UX: nothing new to press. While a photo is still decoding its surface shows what a photo
added during a show shows today (the same placeholder, never a test pattern or a white frame),
and its thumbnail in the library fills in when ready. A photo that fails to open says so the way
a missing file does today, with the file's name and "Find it". During a live show: the frames
keep going, and a surface whose photo is not ready stays dark, not grey. Headless `lumap render`
and the goldens stay synchronous, so a render never comes out with a missing photo.

Done looks like: the task's test (a show with a slow fake photo opens and frames go on), plus
one that `lumap render` of the same show waits for the photo, plus the check that the content
thread's mirror keeps asking for a photo still decoding. CHANGELOG line: "A show with many big
photos opens without a pause".

Size: one change.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
