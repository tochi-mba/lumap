---
id: scan-buttons-that-do-what-they-say
title: Scan: Stop keeps finished projectors, aiming ends by itself, Scan anyway works
status: open
priority: 2
area: scan
files: []
depends: []
added: 2026-12-22
---
What is left of the audit of 2026-12-22. The rest is written and waits for a build: see
`docs/plans/untested/scan-buttons-that-do-what-they-say.md`.

1. Stop during a scan of several projectors deletes the ones already done (`cancel` and
   `discard_staged` in `crates/lumap-session/src/scan/session.rs`); a failure or Blackout part-way
   does the same through `fail`. lumap now says so, but it should keep them: "Stopped. Left and
   Middle are scanned and kept. Right is not." with *Scan Right*. This takes scans into the show
   (`adopt`: an undo step, and scan folders written and removed), so it is not a change to write
   without running it. A projector whose photos are still being decoded has to be waited for.
2. There is no Stop while a scan is decoding. It belongs with 1: what is decoded is kept.
3. *Aim it* ticks only while the Camera card is drawn (`tick_wall_aim`,
   `crates/lumap-app/src/editor/panels/steps/camera_aim.rs`): leaving Rig leaves the squares on the
   wall and the 3-minute limit cannot fire. Tick it once a frame from the app; on leaving or after
   3 minutes the squares come off and a line says "Aiming stopped." It changes what projectors show.
4. *Scan anyway* when the camera sees none of the projector's light goes back to the same screen
   (`panels/scan/adjust.rs`, and `framed` in `scan/session_tick.rs`, which drops the answer when the
   view is blind). Take the button away there and say what to do: "The camera does not see the
   projector's light. Turn it towards the lit wall, or choose another camera." with *Try again* and
   *Switch camera*.
5. A failed scan carries only words (`Phase::Failed(String)`,
   `crates/lumap-session/src/scan/session.rs`), so `after_scan`
   (`crates/lumap-app/src/editor/panels/scan/preflight.rs`) looks for "The camera" in them to tell
   whether the camera ended it. Say which kind it was where `fail` is called, and match on that.

Done when each has a test through the UI, in `ui_tests/scan_buttons_tests.rs`. No scan or aiming
starts by itself, and nothing here runs in a live show except Stop. Guide: `docs/rig/scan.md`, which
says today that a stopped scan keeps nothing. CHANGELOG under Fixed.

## Docs & ADRs to update

- `docs/rig/scan.md` (what Stop keeps, aiming, *Scan anyway*) and `docs/reference/troubleshooting.md`.
- No ADR expected.

Note (2026-12-22, worktree-agent-a244cb6618f1d86cb): Written 2026-12-22, not built or run: see docs/plans/untested/scan-buttons-that-do-what-they-say.md
