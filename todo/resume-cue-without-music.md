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

Note (2026-12-22, worktree-agent-a0cc097a2ad9f4f2a): Written 2026-12-22, not built or run: see docs/plans/untested/resume-cue-without-music.md. Done there: the button brings the cue back and asks the player for nothing. The claim that GO then starts this cue's song from its beginning is wrong: GO (cue_go_next) runs the NEXT cue, and start_music in state/music.rs puts the song at that cue's place, or leaves the music alone when the list does not run itself; only GO on the first cue starts the song from its beginning. So the line says 'Last night's cue is back without its music. GO on the first cue starts the music.' LEFT, not written-first work (it changes what the wall does after a resume, so it is built and second-reviewed): (1) a list whose every cue follows on still starts its song by itself when it comes round to cue 0, in tick_cues (state/music.rs, 'The list came round again'). Either resume_last_night also calls editor.cues.hold() after cue_go, so the list rests on last night's cue until GO (the wall then stops moving on by itself), or tick_cues skips start_music(0, at) while a resumed list has had no GO. (2) Resumed::go_live (resume.rs), the restart after a crash, still starts the song through cue_go_id; whether it should is for decision D6 (black, 'Carry on from here?', one key).
