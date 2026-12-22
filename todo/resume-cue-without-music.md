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

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3): a first attempt called jukebox.stop() after cue_go in resume_last_night. Read, not built. It was sent back: stopping the music makes Editor::show_running() false for a cue that waits for GO, so a_show_plays() in state/ambient_night.rs turns false and the night layer (wind-down, Sleep, Path Light), 'hide during show' memory pins and the edge glow come over the show's picture, which before waited until the song ended; and a list that loops still starts its song without a GO when tick_cues comes round to the first cue (start_music(0, at) in state/music.rs). This is what the wall shows after a restart, so it is the dangerous kind: build it, test it and have a second reviewer. Candidate cures, untried: jukebox.pause(clock) instead of stop() (playing() stays true, but show_paused() turns true and the app would offer Resume), or tick_cues skipping start_music until there has been a GO. Resumed::go_live after a crash still starts the song (D6).
