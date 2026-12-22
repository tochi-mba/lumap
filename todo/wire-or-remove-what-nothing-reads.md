---
id: wire-or-remove-what-nothing-reads
title: Controls and code that nothing reads are wired or removed
status: open
priority: 2
area: app
files: [crates/lumap-session/src/vision.rs]
depends: []
added: 2026-12-20
---
Wiring review 2026-12-20 (153 claims sampled, 17 not true as written; 356 public items with no production caller). Nothing calls: the Kinect / depth bridge (vision.rs 286 polls a slot only a test fills; DepthBridgeReceiver::start and KinectBridgeSupervisor in lumap-sources live_input/os.rs 437); the companion talk policy setter (state/notify.rs 709); caught_shadow (room/shadows.rs 49); player_hands; the cameras' one trust table (eyes/trust.rs 119); followers' Stay before switching (ambient_follower.rs 609), memory-pin chime tick, Gyro sensitivity, gyro Custom loop file, Walk the Room zone chip, the Wi-Fi automation card (lumap-core rules/suggest.rs 65), widget control prefs, POST /api/screens/remote-preview. Decide each: wire it or remove it and its control. The installer ships a Python runtime and lumap_assistant that nothing runs (installer/build.ps1 36-43). The studio Cargo feature gates nothing; test doubles and 1,600 lines of synthetic rooms compile into the release; old copies sit beside replacements (recorder/multicam.rs 98, sighting.rs 400, seven Wi-Fi join functions, PictureDestination). Suggested gate: xtask fails on a public item with no caller outside tests.

Where it lives: the paths and line numbers are in the text above, from a reading on 2026-12-20;
they were not checked again line by line on 2026-12-22 and may have moved. Before touching one,
prove it: grep for a caller outside tests, and for a control, follow it from the widget to the
value and to whatever should read it.

UI/UX: this is a UI task wherever a control is involved. A person today can move *Gyro
sensitivity*, pick a gyro *Custom* loop file, press the Walk the Room zone chip, set "Stay
before switching" on a follower, or fill in the Wi-Fi automation card, and nothing happens. That
is a broken promise on screen.
- Wired: the control does what its name says, proved by a test that drives the real control (a
  kittest by its accessible name, or the route for `POST /api/screens/remote-preview`) and sees
  the effect.
- Removed: the control goes, with its help text, its guide sentence and its entry in
  docs/terms.json. A show or settings file that still holds the old value must open with no
  error and no warning (the value is ignored). Say each removal in CHANGELOG under Removed, in
  the person's words ("The Gyro sensitivity slider is gone: it never did anything").
- Never leave a control greyed with no reason as a half-way.
- Decided (D14): the Kinect / depth bridge is kept, hidden and said as 'not yet'
  (kinect-decide-wire-or-say-not-yet owns it: do not remove it here); the unused Python runtime
  and lumap_assistant leave the installer. Take them off the list of what lumap says it ships
  (docs/platforms.json, docs/reference/requirements.md, NOTICE.md).
For code with no control (test doubles in the release, old copies, the `studio` feature): No UI:
nothing a person sees changes; the installer gets smaller.

Done looks like: for every item in the list above, one line in the change: wired (with its
test) or removed (with what else went). `cargo xtask ci` passes. If the gate is built: an xtask
that fails on a public item with no caller outside tests, with an allow-list that starts empty
or says why for each entry.

Split when taken (each one change):
1. The dead controls a person can touch (gyro sensitivity and loop file, zone chip, Stay before
   switching, memory-pin chime, Wi-Fi automation card, widget control prefs): wire or remove.
2. Vision and companion code nobody calls (depth bridge, talk policy setter, `caught_shadow`,
   `player_hands`, the trust table, the remote-preview route).
3. What ships and should not (the Python runtime and lumap_assistant in installer/build.ps1,
   test doubles and synthetic rooms in the release, the `studio` feature).
4. Old copies beside their replacements.
5. The xtask gate.
Decided (D14): 2 keeps the depth bridge; 3 removes the Python runtime. `caught_shadow` stays too: room-caught-shadow-hold-still-ring and room-keep-your-shadow build on it.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D14 decided: the Python runtime and lumap_assistant leave the installer; the Kinect code is kept and belongs to kinect-decide-wire-or-say-not-yet. Audit section 4: caught_shadow is not to be removed, two room to-dos build on it.
