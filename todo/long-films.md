---
id: long-films
title: Hours of film without surprises: space known beforehand, no second copy, music safe from a crash
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/record/sound.rs, crates/lumap-sources/src/recorder/writer.rs, crates/lumap-sources/src/recorder/files.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: []
added: 2026-12-15
---
What is wrong: **A long film needs its own size again in free space, twice.** Seen in the code:
`files.rs:192-209` copies it to tidy it, `record/sound.rs` copies it again for the music. The
limits (500 MB, 2 GB, `files.rs:18-20`) do not count that. An hour is about 3.6 GB. When the copy
fails, the film stays silent.

What is wrong: **What was heard is only in memory.** Seen in the code: after a crash or power cut
the film survives, its music is lost for good. A large leftover is also tidied before the *next*
film starts (`writer.rs:443`), so that film's first minutes are missed.

The plan: Long films.

**What:** hours without surprises: space known beforehand, no second and third copy, music safe
from a crash.
**Why you would notice:** "About 9 hours fit" on the card, and a film ready seconds after you
stop.
**How:** write with ffmpeg's `hybrid_fragmented`, so finishing writes an index in place instead of
copying (check that the pinned 8.1 build lists it; else keep the copy). Keep a small journal
beside the film of what was heard and each camera's delay. The music step still makes one copy, so
count it: warn when free space is under film so far plus 500 MB. Tidy leftovers at start-up in the
background, never before a new film. After 2 hours begin a new part, shown as one take.
**Files:** `record/mod.rs:208-246`, `recorder/files.rs`, `writer.rs:443`, `record/sound.rs`,
`record/app.rs`, `record.rs`.
**Needs:** nothing.
**Risk and fallback:** a film cut off by a crash still needs tidying once: the journal says it was
not finished.
**Done when:** a test kills the writer and gets the film *with* its music next start; a 3-hour
fake film finishes without a second video copy.
**Size:** medium. **Value** 3. **Sure** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
