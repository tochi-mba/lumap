---
id: kinect-empty-mask-must-not-mean-nobody
title: Kinect: an idle depth mask must not say the room is empty
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs, crates/lumap-vision/src/depth_input.rs]
depends: [kinect-decide-wire-or-say-not-yet]
added: 2026-12-22
---
Audit 2026-12-22. Any depth mask, even an empty one, replaces the webcam's presence and clears cannot_see (vision.rs 870-874), so an idle Kinect makes the room read 'nobody'. A ping alone keeps the last mask alive (depth_input.rs 726-730) and bodies or hands that leave are never removed (703-709), so frozen joints keep going out on OSC. Depth is polled only when the webcam delivers a picture (vision.rs 754, 780), so with no camera the 1.5 s watchdog never fires and its test passes on a timing race. Done: depth and webcam presence are joined, not replaced; data older than the watchdog is dropped, bodies that leave go; the poll runs on its own clock; each has a test with no webcam frame arriving.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Only worth doing if the owner decides to build the Kinect for real** (todo/kinect-decide-wire-or-say-not-yet.md). Nothing in production starts the depth receiver today, so no room is hurt by this yet.

**In plain words:** three faults in how depth data and the webcam are joined.
1. Any depth picture, even an empty one, replaces what the webcam says about who is in the room. An idle Kinect makes lumap think the room is empty, so the room may go to sleep with people in it.
2. A "still alive" ping keeps the last picture for ever, and bodies and hands that left are never taken away, so frozen hands keep being sent to games.
3. Depth is only looked at when the webcam delivers a picture. With no webcam the 1.5 s watchdog never runs; its test passes by luck of timing.

**Where it lives:** crates/lumap-session/src/vision.rs and crates/lumap-vision/src/depth_input.rs (line numbers above are the audit's).

**UI/UX:** no new control. What a person notices:
- The room does not fall asleep, dim or say "nobody here" while somebody sits in view of the webcam.
- When depth data stops, the camera card says "The depth sensor stopped answering" within two seconds, and lumap goes on with the webcam alone.
- Hands that left are gone from games and from OSC at once.

**Done looks like:** tests that send no webcam frame at all: (1) an empty depth mask with a person in the webcam's last picture still reads "somebody"; (2) pings alone for 2 s drop the old mask and its bodies; (3) the watchdog fires on its own clock, with a fake clock, not by sleeping. Each test must fail on today's code. CHANGELOG.md only if the Kinect is reachable by then.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
