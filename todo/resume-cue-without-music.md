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

## Checked against the bar (2026-12-22)

What the person meets today: they press "Put last night's show back on the wall" in the
morning, and last night's song starts playing out loud though nobody pressed GO.

Where it lives (seen by grep, 2026-12-22): `resume_last_night` in
`crates/lumap-session/src/resume.rs` (311) calls `editor.cue_go(idx, clock)` at 393 (and
`cue_go_id` at 52). The fake output for tests is `FakeOut` (`lumap-sources`, `audio/player.rs`).

UI/UX: after the button, the cue's look is on the wall, the cue is selected in the list, and it
is silent. The note beside the wall line says what a person needs to know, in the note's own
style: "Last night's cue is back. Press GO to start its music." GO then starts the song from
its beginning, as a first GO does. Nothing else changes; blackout and the master behave as
ever.

Done looks like: the task's test (resume a cue that has a song, nothing is heard from the fake
output, the look is on and the cue is selected), plus one that GO afterwards starts the song.
CHANGELOG line under fixes; `docs/get-started/first-light.md` or wherever "last night" is
described, if it says the music comes back.

Size: one change.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
