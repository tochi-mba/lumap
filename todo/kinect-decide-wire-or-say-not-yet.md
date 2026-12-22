---
id: kinect-decide-wire-or-say-not-yet
title: Kinect: said as 'not yet' and hidden, its code kept, and nothing says it works
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/live_input/os.rs, tools/lumap-kinect-bridge/README.md, crates/lumap-core/src/bedside_dock.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (Kinect and depth flows, 26 findings). No Kinect flow can be reached: nothing in production starts DepthBridgeReceiver or KinectBridgeSupervisor (vision.rs 293 is a slot only a test fills, live_camera_osc.rs 745; os.rs 453 enabled: false). tools/lumap-kinect-bridge (C#) is a stub: both backends send empty masks and a ping in a loop and never read the sensor (KinectV2Backend.cs 54-61), CI does not build it, the installer does not ship it, and its README reads as working. Decide with the owner: build it for real (then the four to-dos kinect-* below come first) or take it out. Until then, done is: the bridge README says it is a stub, bedside_dock.rs 26 stops recommending 'Kinect v2 depth tracking', the headings in docs/rig/camera.md 260 and several-cameras.md 164 say 'planned' in the heading, tryout/dark-room-presence-and-kinect-bridge.md no longer names to-dos that do not exist, and plugging in a Kinect says in the camera list that lumap uses its colour picture only (camera.rs 178).

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Decided (D14): the Kinect is said as 'not yet' and hidden, and its code is kept.** Neither built nor taken out now. The "until then" list is the whole of this to-do. It is small and can be finished in one change.

**Checked:** `KinectBridgeSupervisor::new` has `enabled: false` (crates/lumap-sources/src/live_input/os.rs line 453); `NIGHT_STANDUP_HONEST_NOTE` in crates/lumap-core/src/bedside_dock.rs (line 26) names "Kinect v2 depth tracking"; docs/rig/camera.md (line 260) and docs/rig/several-cameras.md (line 164) already say "planned" in the sentence, not in the heading; tryout/dark-room-presence-and-kinect-bridge.md exists.

**UI/UX of the "until then" part:**
- A person who plugs in a Kinect sees it in the camera list as a camera. Under its name: "lumap uses this Kinect's colour picture only. Its depth sensor is not used yet." No button that does nothing.
- The bedside note stops promising a Kinect: "In total darkness lumap cannot see you stand up without an infrared camera or a little light. The big button on the bedside phone always works."
- The guide's two headings say "Depth sensors (planned)".
- tools/lumap-kinect-bridge/README.md starts with "This is a stub. It does not read a sensor. lumap does not start it."
- Nothing else in the app, the site or the changelog says lumap works with a Kinect's depth: grep for "Kinect" and "depth sensor" in docs/, site/, README.md and CHANGELOG.md and fix each.

**Not now (kept for the day the owner asks). If the owner says build it:** the four kinect-* to-dos come first (socket, empty mask, says why it stopped), then the bridge itself, CI building it and the installer shipping it, each its own task. **If the owner says take it out:** delete the bridge, the supervisor, `DepthBridgeReceiver` and the three kinect-* to-dos in one change.

**Done looks like (until then):** the five texts above changed; a UI test with a fake camera named like a Kinect reads the line in the camera list; `cargo xtask docs` run and both committed; the try-out card no longer names to-dos that are not on the list; CHANGELOG.md says nothing, or one line under fixes ("lumap no longer says it uses a Kinect's depth").

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D14 decided: Kinect is 'not yet' and hidden, the code stays; this to-do is the 'until then' list only. It owns the Kinect question (audit U7); wire-or-remove-what-nothing-reads leaves the depth bridge alone.
