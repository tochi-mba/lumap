---
id: scan-work-off-the-frame
title: A close-up and a camera slot check do not freeze the app
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/lab/closeup.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). Seconds of scan work run on the frame thread (lab/closeup.rs 168, panels/steps/camera_slots.rs 467-472): use the store's worker. Time not measured.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## What is wanted

Two things freeze the whole window for seconds, because scan work runs on the thread that draws: taking a close-up (`crates/lumap-app/src/editor/lab/closeup.rs`, about line 168) and the check of a camera slot (`crates/lumap-app/src/editor/panels/steps/camera_slots.rs`, about lines 467 to 472). While the window is frozen the projector's picture can stall too. Move both to the scan store's worker (`crates/lumap-session/src/scan/store.rs`, `workers.rs`), as other scan work is. Paths checked by grep 2026-12-22; line numbers are the review's and may have moved. Add `camera_slots.rs` to `files:` when taken.

## Done looks like

- Measure first: the time each takes on the frame thread today, written in the change (the review did not measure it).
- Neither call blocks a frame: a test drives the camera slot check through the UI (egui_kittest) with a fake camera that takes 2 s, and the harness keeps stepping frames meanwhile; the lab route for a close-up answers when the worker is done, tested through the route (`ui_tests/lab_batch3_tests.rs` or the lab's own tests).
- A second press while one is running does not start a second job.

## UI/UX

- While it works the button shows it is busy in words ("Checking..." / "Taking a close-up...") with a spinner, is disabled with that reason as its hover, and the rest of the window stays usable.
- It can be stopped: *Stop* beside it, or it ends by itself when the card is left. A failure says what failed and the next step ("The camera did not answer. Retry camera."), using the words `panels/scan/preflight.rs` has.
- During a live show the projector's picture never waits for either; neither can start during a show if it would put a pattern on the wall. Blackout is not delayed.
- Accessible names unchanged. Guide: `docs/rig/scan-details.md` only if it describes the wait. CHANGELOG under Fixed ("lumap no longer freezes while it checks a camera").

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
