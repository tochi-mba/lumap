---
id: sound-of-the-room-in-the-film
title: Music from another program is in the film too
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/sound.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: [hear-anything-the-computer-plays, camera-delay-measures-itself]
added: 2026-12-15
---
The plan: The sound of the room.

**What:** music from another program in the film too.
**Why you would notice:** films of evenings with your own playlist are no longer silent.
**How:** a choice on the Recording card: **The show's songs** (as now), **What this computer
plays** (samples from `hear-anything-the-computer-plays`, which brings the `wasapi` crate). It is
written as a second sound track beside the film and mixed when it finishes, with the camera's
delay. Later **A microphone**, for voices.
**Files:** `recorder/sound.rs`, `record.rs`, and the `live_input/system_sound.rs` of that task.
**Needs:** `hear-anything-the-computer-plays`, and `camera-delay-measures-itself`. **That task
promises on screen "The sound is never saved or sent".** This would make it untrue, so it needs
its own switch and its own words: "The sound is saved in the film, on this computer only".
**Risk and fallback:** it would also record notification sounds; say so next to the choice. Where
it cannot start, film without it and say so.
**Done when:** a fake sound source ends up in the film at the right second; the choice is off by
default.
**Size:** small once that task is done. **Value** 3. **Sure** 4.

**Order:** 3, 2, then 1 (they share one idea: can this camera be trusted?), 4, 9, 5, 8, 6 (guide),
7, then the rest.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
