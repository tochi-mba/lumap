---
id: recording-says-where-and-why
title: Recording: the 4 GB limit, what OSC and the phone hear, and a read-only folder before the show
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/record/app.rs, crates/lumap-sources/src/recorder/writer.rs, crates/lumap-sources/src/recorder/room.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22. Done on 2026-12-22: words that fit the camera, the refused folder with its two
buttons, the closing window (`editor/record/closing.rs`), "Show the film", the missed-show pill,
plain words for ffmpeg's errors, and free space and setlist shows in the Go live check
(`recorder/room.rs`). What is left:

1. `/record/active` stays on through "adding the music". It is sent by `record_feedback` in
   `editor/record/app.rs`, only when the whole recording is over. Wanted: off when filming stops,
   and a second address or value that says "adding the music", listed in `docs/reference/osc.md`,
   with an OSC test. Left because the OSC side belonged to another crew.
2. Owner decision D2: a recording starts only from a person, never from OSC on the network. The
   `/record/*` addresses still start one (`state/control.rs`). Nothing was widened here; closing
   that way in is for whoever holds the OSC server.
3. The 4 GB limit of a FAT drive splits the film into another folder, once
   (`Writer::broke` in `recorder/writer.rs`): a second full file ends the film. Wanted: the next
   file in the same folder, as often as it takes, and the result says so.
4. The phone remote's Show tab says only "REC - Stop" / "Record" (`remote.js`). Wanted: the same
   words as the app (getting ready, wake the phone, adding the music). The page is
   `crates/lumap-control/src/web/` and its assets, held by another crew.
5. The Go live check sees a folder that cannot be made (a drive that is gone), not one that is
   there and read-only: that is only found when the film starts, and is said then. A phone with a
   camera name that does not say so (a model number) is treated as a webcam
   (`live_input/camera/names.rs`).

None of these words is ever on the projector, and a recording problem never stops or dims a show.

## Docs & ADRs to update

- `docs/perform/recording.md`, `docs/reference/osc.md`, `CHANGELOG.md`.
- ADR: none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
