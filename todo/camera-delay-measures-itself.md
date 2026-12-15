---
id: camera-delay-measures-itself
title: Every camera's delay is measured by itself, kept, and used for its own film
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/record/app.rs, docs/perform/recording.md, crates/lumap-sources/src/recorder/mod.rs, crates/lumap-sources/src/recorder/angles.rs, crates/lumap-session/src/scan/store.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs]
depends: []
added: 2026-12-15
---
What is wrong: **The music is out of step in any film made after a restart.** Seen in the code.
- *You meet:* you scan on Saturday and film on Sunday: the songs run ahead of the picture by the
  phone's whole delay (often a second or more). Nothing says so.
- *Evidence:* the delay lives in memory only (`live.rs:60`, set at `live.rs:400` when a scan
  ends). `record/app.rs:72` uses zero when it is missing. `docs/recording.md:39` promises "the lag
  the last scan measured". One delay is also used for every camera's film
  (`recorder/mod.rs:559-563`).

The plan: The delay measures itself.

**What:** every camera's delay is measured whenever there is a chance, kept, and used for its own
film.
**Why you would notice:** the music fits the film, also tomorrow.
**How:** one store, `CameraTimes`, by camera key, saved beside the scans: value, spread, when,
how. Filled by scans, by `camera-proves-it-sees-the-wall`'s check, and by the recording flash,
whose moment is known and already found in the film (`recorder/angles.rs`). `record/app.rs` gives
`Music` each film's own delay. With none known: lay the music, and say "The music may be out of
step: **Measure the delay**". While recording, the camera's brightness against the show's
(`camera-proves-it-sees-the-wall`'s second step) can refine it.
**Files:** `scan/store.rs`, `live.rs`, `record/app.rs`, `recorder/mod.rs`, `sound.rs`,
`angles.rs`, `camera_slots.rs`, `docs/recording.md`.
**Needs:** nothing for the first part. `sound-delay-that-measures-itself` is a different delay
(the speaker's). A film needs both: the camera's from here, the speaker's from there.
**Risk and fallback:** a phone's delay changes from day to day, so anything older than 12 hours
says "from yesterday" and the next check replaces it. A slider on a take, **Music earlier /
later**, fixes any film afterwards.
**Done when:** a test restarts lumap and finds the delay again; two cameras with different delays
get two offsets.
**Size:** medium. **Value** 4. **Sure** 5.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
