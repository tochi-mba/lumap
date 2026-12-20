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

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
