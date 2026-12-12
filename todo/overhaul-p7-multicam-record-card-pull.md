---
id: overhaul-p7-multicam-record-card-pull
title: Wire async multi-angle Recorder, projector SYNC_FLASH_CODE pulse, and ActionCam SD card pull UI
status: open
priority: 3
area: record
files: [crates/lumap-app/src/editor/record/mod.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/record/multicam.rs, crates/lumap-app/src/editor/record/card_film.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: [overhaul-p4-actioncam-multicam-sync, overhaul-p7-perform-console-livelock]
added: 2026-12-12
---
Connect existing Batch 15/16 multi-angle recording and Sightline SD-card pull backends into live UI.

What & Why:
- `multicam.rs` (`record_multi_angle_take`, `SYNC_FLASH_CODE`, `detect_flash_start_frame`) and `card_film.rs` (`fetch_card_clip_over_tcp`, `align_card_clip_by_flash`) are compiled with 0 UI/runtime callers; `Recorder` & `record/app.rs` hardcode a single Main `CameraStream`; `outputs.rs` never emits `SYNC_FLASH_CODE`; and `"Record every show"` conflicts across `record.rs`, `settings.rs`, and `playlist.rs`.

Changes:
1. Extend `Recorder` / `tick_record` to capture an arbitrary selected set of camera slots (`Main`, `SecondView`, `AudienceView`, `FilmOnly`) asynchronously via per-angle `Writer`s, computing leading flash sync offsets cleanly.
2. Add opt-in 0.5s `SYNC_FLASH_CODE` projector start pulse in `outputs.rs` on record start (auto-suppressed if a show is already running).
3. Unify recording policy into 1 clear setting (`Off | Every Live Show | Playlist Opt-in`) and expose multi-angle toggles + async `"Pull 1080p SD Card Clip"` button for `CameraKind::ActionCam` angles inside `panels/steps/record.rs` (warning clearly that card transfer pauses live view).

Done looks like:
- Multi-stream fake-camera recording test writing parallel `<show> - take NN - <cam>.mp4` files with detected flash sync offsets, plus background SD card pull UI integration test.
