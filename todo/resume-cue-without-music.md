---
id: resume-cue-without-music
title: Last night's cue comes back without starting its song
status: open
priority: 3
area: music
files: [crates/lumap-session/src/resume.rs]
depends: []
added: 2026-12-20
---
When last night comes back with the ambient scene off, resume_last_night runs the cue with cue_go, which starts its song while the show is not live. Select the cue and put its look on, and leave the music until GO. Done when a test resumes a cue with a song and hears nothing from the fake output.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
