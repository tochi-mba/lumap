---
id: film-that-looks-good
title: The film shows colours instead of white blobs
status: open
priority: 2
area: record
files: [docs/perform/recording.md, crates/lumap-sources/src/live_input/camera/reopen.rs, crates/lumap-sources/src/live_input/camera/ffmpeg.rs, crates/lumap-sources/src/live_input/camera/mod.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: [camera-proves-it-sees-the-wall]
added: 2026-12-15
---
What is wrong: **The picture is always asked for at 1280x720**, though `docs/recording.md` speaks
of 1920x1080. Seen in the code: `reopen.rs:83` passes the defaults; nothing sets `CaptureSettings`
anywhere. The film is then cut to the projection, so it gets smaller still.

The plan: A film that looks good.

**What:** the best picture the camera can give, judged on the projection, not on the dark room.
**Why you would notice:** colours instead of white blobs.
**How:** ask the camera what it can do (`-list_options`) once, then choose 1080p at 30 with MJPEG
where offered, 720p otherwise; keep the choice for each camera. A **Test shot** takes one picture
with the show's brightest cue up and measures only inside the projection: "The wall is burnt out:
30 % is pure white". The one thing to do depends on the camera: a USB webcam opens its own
settings window (`-show_video_device_dialog`), the phone page locks exposure lower, any other
phone gets the "hold and slide down" recipe, or lumap offers **Dim the projector 20 % while
filming**.
**Files:** `ffmpeg.rs:92-106`, `reopen.rs:83`, `camera/mod.rs:CaptureSettings`, new
`record/exposure.rs`, `record.rs`.
**Needs:** `camera-proves-it-sees-the-wall` for "inside the projection".
**Risk and fallback:** the largest size may be slow. Measure the real pictures a second for 5 s
and step down by itself.
**Done when:** a test turns an options list into the right choice; a burnt-out test picture is
called that and a good one is not.
**Size:** medium. **Value** 4. **Sure** 3.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
