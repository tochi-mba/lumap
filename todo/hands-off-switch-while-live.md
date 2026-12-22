---
id: hands-off-switch-while-live
title: Hands: one switch turns them off in a live show, and off stays off
status: open
priority: 1
area: vision
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. A sign counts after 0.18 s (lumap-core cammap.rs 225 SIGN_HOLD) and can fire Blackout or the recording toggle (see hands-no-false-signs-in-a-full-room, things-that-answer-people). There is no live off-switch: Follow hands is only in Try your hands, which going live closes (try_hand.rs 207), and the remaining stop, Turn the camera off, also ends the film. Camera off is forgotten at restart though the hint says 'It stays off until you turn it on again' (camera_pill.rs 156; the flag is live state only, live_gamepad.rs 333). Slow hand-reading is never told (vision.rs 869 is read only by the lab; HandSight has no slow state). A covered lens is called a dark room. Done: a Hands pill in show mode and on the phone (H key), kept with the show; camera off is kept in settings; a 'hands are slow' state; no sign can black out or record unless the owner ticked it.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Why:** in a live show a hand sign can black the wall out or start a recording, and there is no way to stop hands being read without turning the camera off, which also ends the film.

**Where it lives:** `SIGN_HOLD` in crates/lumap-core/src/cammap.rs (line 225); `Follow hands` (`FOLLOW`) in crates/lumap-app/src/editor/panels/steps/try_hand.rs; the camera pill and its hint "It stays off until you turn it on again" in crates/lumap-app/src/editor/panels/camera_pill.rs (line 156); who wants hands in crates/lumap-app/src/editor/live_hands.rs; keys in crates/lumap-app/src/editor/shortcuts.rs; the phone's page in crates/lumap-control/assets/. The other line numbers above are the audit's, not rechecked.

**UI/UX:**
- A **Hands** pill in show mode, beside the camera pill. It says "Hands on" or "Hands off" in words (with a hand icon crossed out when off), never by colour alone. Click it or press **H** to switch. It is editor UI: it never appears on the projector.
- Off stays off: it is kept with the show, so the next go-live starts as it was left, and the go-live sheet says "Hands are off" when they are.
- The phone remote's show tab gets the same switch for the owner and the room phone, not for guests.
- Experts: an OSC address in the family of the other switches (look at docs/reference/osc.md for the naming) and a line in docs/reference/shortcuts.md for H.
- Turning hands off does not touch the camera or a film. The hint on `Turn the camera off` is made true: camera off is kept in the settings and holds over a restart.
- A new state, "Hands are slow", shown on the pill when reading falls behind ("Hands are slow: signs may come late"), so nobody waves at a wall that will not answer.
- A covered lens says "The camera sees nothing: is the lens covered?", not that the room is dark.
- No sign can black out unless the owner ticked it, and no sign can ever start a recording (decided, D2: a recording starts only from a key or button on this computer or the owner's phone link). One tick box where hand signs are set up, off in a new show: "A hand sign may black the wall out". A show that already has a blackout rule keeps working but shows the box ticked, so nothing changes silently; a show that has a recording rule keeps the rule switched off and says once "Hand signs no longer start a recording. Use R or the Recording card."
- H does nothing in a text field. Blackout by key (B) always works, hands on or off.

**Done looks like:** UI tests through `LumapApp::frame`: go live, press H, feed a fist: nothing happens, the film keeps running; restart the editor: camera off is still off; a rule that blacks out by sign does nothing until its box is ticked. A phone test flips the switch through the real route. docs/interactive/hands.md, docs/reference/shortcuts.md, docs/interactive/phone-remote.md, CHANGELOG.md. A reviewer who did not write it (show mode, what a phone may do).

**Split when taken:** 1. The Hands pill, H, kept with the show. 2. No sign blacks out unless ticked; no sign records, ever. One hold time for every weighty sign (Blackout, GO, stop the show): the ring of hold-here-touch-here, 1.5 s; ordinary signs 0.8 s. things-that-answer-people and hold-here-touch-here cite this. 3. Camera off kept in settings. 4. "Hands are slow" and the covered lens. 5. The phone's switch.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided: a hand sign never starts a recording, so the tick box 'A hand sign may start a recording' is gone and an old rule is switched off with a line saying so. This to-do is the rule for hands in a live show (audit C5); things-that-answer-people and hold-here-touch-here cite it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C5: one hold time picked by the lead (the longer, safer one): 1.5 s for weighty signs, 0.8 s for the rest, as hold-here-touch-here has it; the 0.6 s of things-that-answer-people goes.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): the same `/record/toggle` can also be tied to plain movement in a camera zone (panels/steps/watch.rs 130), not only to a hand sign. One gate for every way a recording can start is a-recording-starts-only-from-a-person; part 2 here uses it.
