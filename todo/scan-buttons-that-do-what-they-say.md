---
id: scan-buttons-that-do-what-they-say
title: Scan: Re-align, Scan anyway, Stop and the recovery box do what they say
status: open
priority: 2
area: scan
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The drift check says 'the camera moved since the scan. Scan again.' yet its only primary button is Re-align, which compares by camera pixel and so moves surfaces wrongly (panels/scan/done.rs 861, 875). 'Scan anyway' is offered when the camera sees none of the projector's light and silently returns to the same screen (panels/scan/adjust.rs 179, scan/session_tick.rs 471, 481). A scan that failed for a reason that is not the camera still gets Retry camera / Switch camera (panels/scan/mod.rs 203, preflight.rs 98, 167). Stopping a scan of several projectors deletes the ones already done and says only 'Stopped.' (scan/session.rs 580, panels/scan/mod.rs 236). 'Aim it' only ticks while the Camera card is drawn: leaving Rig freezes it with the squares on the wall and the 3-minute timeout cannot fire (steps/camera_aim.rs 101). 'Scan this projector' on one with no display is not refused (confirm) and the all-projectors message omits the Win+P hint displays.rs 143 has. Minor: no Stop while decoding, scan button lit under blackout, four names for one scan, photo delete without a question. Done: each of these has a test through the UI; Stop keeps finished projectors and says so; aiming ticks in the session.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22; `files:` is empty, fill it when taken)

- Scan panel: `crates/lumap-app/src/editor/panels/scan/` (`mod.rs` has "Stopped." and the Re-aligning state; `done.rs` the results; `adjust.rs` has the *Scan anyway* button; `preflight.rs` has `RETRY_CAMERA` "Retry camera" and `SWITCH_CAMERA` "Switch camera").
- *Re-align* is also a button in `panels/status_bar.rs`, and the moved check is `crates/lumap-app/src/editor/moved.rs`.
- Session side: `crates/lumap-session/src/scan/session.rs`, `session_tick.rs`. Aiming: `crates/lumap-app/src/editor/panels/steps/camera_aim.rs`. Displays: `crates/lumap-app/src/editor/displays.rs`.
- UI tests to extend: `ui_tests/scan_again_tests.rs`, `scan_first_tests.rs`, `preflight_tests.rs`, `takes_scan_tests.rs`.
- This was read from the code, not run. Run each case first and strike what is not true.

## UI/UX, case by case

1. Camera moved since the scan. The message says scan again, so the bright button is *Scan again* and *Re-align* is the second, with a hover that says when it is right: "Only if the camera was nudged a little and nothing else moved." If Re-align would move surfaces wrongly it is not offered at all.
2. The camera sees none of the projector's light. *Scan anyway* must either scan or not be there. Say what is wrong and the next step: "The camera does not see the projector's light. Turn it towards the lit wall, or choose another camera." with *Try again* and *Switch camera*.
3. A scan that failed for another reason shows that reason and *Scan again*, not the camera buttons.
4. Stop during a scan of several projectors keeps the finished ones: "Stopped. Left and Middle are scanned and kept. Right is not." with *Scan Right*. Stopping asks nothing; it never deletes.
5. *Aim it* ticks in the session, so leaving Rig does not freeze squares on the wall: after 3 minutes, or on leaving, the squares come off and a line says "Aiming stopped."
6. *Scan this projector* on a projector with no display is refused with the reason and the Win+P hint `displays.rs` has; the all-projectors message carries the same hint.
7. Minor: a Stop while decoding; the scan button is off under blackout with a hover "Blackout is on: turn it off to scan"; one name for a scan everywhere (choose it, list it in `docs/terms.json`); deleting a photo asks "Delete this photo?" *Delete* / *Keep*, or is undoable.

For all: every button has a unique accessible name and is reachable by Tab; a disabled button says why in its hover; no state is shown by colour alone. Nothing here may run during a live show except Stop. Guide: `docs/rig/scan.md` and `docs/reference/troubleshooting.md`. CHANGELOG under Fixed.

## Split when taken

1. Stop keeps finished projectors (it loses work today). 2. Re-align and Scan anyway. 3. The recovery box by cause. 4. Aiming in the session. 5. The no-display refusal and the minor ones.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
