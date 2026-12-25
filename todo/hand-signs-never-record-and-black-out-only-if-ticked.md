---
id: hand-signs-never-record-and-black-out-only-if-ticked
title: No hand sign starts a recording, and none blacks the wall out unless the owner ticked it
status: open
priority: 1
area: vision
files: [crates/lumap-core/src/camlearn.rs, crates/lumap-core/src/cammap.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/live_hands.rs, crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-22
---
Part 2 of hands-off-switch-while-live. It touches Blackout, GO and recording: build it, test it, and have it read by somebody who did not write it.

**Why:** a sign counts after 0.18 s (SIGN_HOLD in cammap.rs), and can black the wall out or start a recording in front of people. Teaching a new sign to record is refused already (starts_a_recording in camlearn.rs), but a tie or an automation saved before that still records.

**Wanted:**
- No sign ever starts a recording (owner's decision D2: only a key or button on this computer, or the owner's phone link). A show that has such a tie or automation keeps it switched off and says once: "Hand signs no longer start a recording. Use R or the Recording card."
- One tick box where hand signs are set up, off in a new show: "A hand sign may black the wall out". A show that has a blackout tie or automation on a sign opens with it ticked, so nothing changes silently.
- How long a sign is held (1.5 s for Blackout, GO and stop the show, 0.8 s for the rest) is signs-are-held-and-say-why-not, not this one.
- Zones are not hands: they keep working as they do.

**Look at with it (read in the code, not run):**
- Hands off no longer ends a blackout that a sign holds (send_camera_patches in live_camera.rs; test hands_off_lets_go_of_what_a_sign_holds_but_never_lights_the_wall). Two ways are left, with hands on: the camera stops or freezes (let_go in live_camera.rs), or the fist opens. Either sends blackout off and lights the wall, also when somebody had blacked it out with B before the fist closed. A blackout a person asked for with B must stay. A zone does the same, on purpose today (a_camera_that_stops_lets_go_of_what_it_held).
- A sign or a zone can be tied to /camera/hands itself in a show file; no sign should be able to switch hands on.
- Hands switched on again while a sign is already being made: that sign counts as a new press at once. It should have to be made anew.
- rules.rs is at 999 lines: put new code in a file of its own.

**Done:** tests that feed signs through camera_events: a saved record tie and a saved record automation do nothing and say so once; a blackout sign does nothing until ticked; an old show with one opens ticked; B works through all of it.

## Docs & ADRs to update

- docs/interactive/hands.md, docs/interactive/zones-and-gestures.md, docs/ambient/automations.md, docs/reference/osc.md if the tick box gets an address.
- docs/ordinary-names.txt for the tick box; rebuild the site pages.
- An ADR: what a hand sign may do in a live show, and why.

Note (2026-12-22, w4/hands-off-switch-while-live): Third reading of hands-off-switch-while-live: hands on again while the fist is still closed blacks out a wall somebody had lit with B, and opening it then ends the blackout that hands off had kept. The sign has to be made anew.
