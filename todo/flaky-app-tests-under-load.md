---
id: flaky-app-tests-under-load
title: Three lumap-app tests fail under a full parallel run and pass alone
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/record/tests.rs, crates/lumap-app/src/editor/scan/checks_tests.rs, crates/lumap-app/src/editor/ui_tests/show_tests.rs]
depends: []
added: 2026-12-08
---
On Windows, cargo test -p lumap-app failed a_camera_that_drops_out_is_held_and_counted_and_the_one_that_comes_back_is_followed (87 frames where 91 expected), a_camera_that_sends_plain_black_is_given_one_white_not_two (the camera never opened) and media_dialog_accepts_video_when_ffmpeg_exists (no frame from the video) in one full run; all three pass alone. Each waits on wall-clock time; make them wait on the event instead, or give them a fake clock. Done: 10 full runs in a row with no failure.
