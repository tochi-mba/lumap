---
id: takes-shelf
title: Your films as pictures on the Recording card: play, trim, send to the phone
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/panels/steps/record_cut.rs, crates/lumap-sources/src/recorder/takes.rs, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-15
---
The plan: The takes shelf.

**What:** your films as pictures, newest first, on the Recording card: length, date, show, music
or not.
**Why you would notice:** you find last night's film, play it, cut it and send it without opening
a folder.
**How:** each take gets a small picture from its brightest tenth, made by ffmpeg when it finishes.
Buttons: **Play** (the system's player), **Trim** (two handles on a strip of ten pictures;
`Encoders::trim`), **Send to phone** (a code for one file, gone after an hour), **Rename**, **Show
in folder**, **Delete** (to the recycle bin). The beat cut becomes a button on a take. Nobody has
to open a header: the shelf is open when there is a take.
**Files:** `record_cut.rs` (split: `takes_shelf.rs`), `recorder/takes.rs`, `record/mod.rs`,
`live_input/os.rs`, `lumap-control/src/web/`.
**Needs:** nothing.
**Risk and fallback:** quick trims start at a whole second (a key picture is written each second):
say "cut to the second".
**Done when:** a UI test plays, trims and renames by accessible name; the shelf of 200 takes opens
without a stutter.
**Size:** medium. **Value** 5. **Sure** 5.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
