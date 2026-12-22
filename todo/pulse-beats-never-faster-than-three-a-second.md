---
id: pulse-beats-never-faster-than-three-a-second
title: The beat the looks answer never comes faster than three a second, whoever hears it, and the bass never steps
status: open
priority: 1
area: music
files: [crates/lumap-session/src/pulse.rs, crates/lumap-session/src/state/editor_ops.rs]
depends: []
added: 2026-12-22
---
What is wrong (read from the code 2026-12-22, not run). `BEAT_GAP_LEAST` in crates/lumap-session/src/pulse.rs promises at most three answered beats a second (owner decision D7), and `PulseFollower::hear` keeps it, but `follow_with_live` passes `LiveEar`'s `beat_hit` through ungated when its tempo is 180 or less. `LiveEar::advance_oscillator` (crates/lumap-sources/src/audio/live_ear.rs) lets its clock hurry by 18 % (0.28 s between beats at 180), and where it snaps to a new tempo it sets the phase outright, so the next beat can come at any distance. `hear` counts from when a beat fell, not from the frame it was shown on, and silence puts the hit to 0 and gives it back whole when the sound returns, which is a rise without a beat. Second: `bass` goes to 0 in one frame below the silence level and back whole in one, and steps at the bar lines of a listened song (`energy_at`).

Done when: one gate passes every beat, whatever its source (lumap's players, listened songs, the outside meter, the live ear), and the gates it replaces are gone; the bass follows what is heard slowly enough that it cannot rise by a tenth more than three times a second; tests through `follow_with_live` and `Editor::hear_music` show it over a minute at 60 and 30 frames a second, with the ear hurrying at 180 and 120, a tempo snap, and a song handing over to the live ear. Built, tested and read by a second agent before it lands: this is light and people.

## Docs & ADRs to update

- docs/design/looks.md, 'No look flashes too fast'; CHANGELOG.md.

Note (2026-12-22, crew4-pulse-beats-never-faster-than-three-a-second): Written 2026-12-22, not built or run: see docs/plans/untested/pulse-beats-never-faster-than-three-a-second.md
