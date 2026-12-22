---
id: kinect-bridge-says-why-it-stopped
title: Kinect bridge: why it stopped is said in words, and it stops retrying
status: open
priority: 3
area: camera
files: [crates/lumap-sources/src/live_input/os.rs, crates/lumap-vision/src/depth_input.rs, tools/lumap-kinect-bridge/Program.cs]
depends: [kinect-decide-wire-or-say-not-yet]
added: 2026-12-22
---
Audit 2026-12-22. The bridge's stderr goes to null and the user would get 'Kinect bridge stopped (exit code: 2)' (os.rs 416-417, 513); it relaunches every 3 s for ever; neither status string is shown anywhere. With the v2 SDK installed the bridge picks v2 over an attached v1 (KinectV2Backend.cs 36-37); Azure Kinect is unknown; an unknown sensor byte or protocol version is dropped with no log (depth_input.rs 75, 792). Bridge hands go out as stage coordinates with no calibration and their index shifts with the webcam's hands (live_camera_osc.rs 450-457); the touch plane is a fixed 2.2 m (Program.cs 19). Done: stderr's last line is kept and shown with what to do, retries back off and stop after five, a wrong version or unknown sensor is named in the camera card, hands from the bridge keep their own index and go through the scan's calibration.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Only worth doing if the owner decides to build the Kinect for real** (todo/kinect-decide-wire-or-say-not-yet.md). If the Kinect is taken out, delete this to-do with it.

**In plain words:** the bridge is a small separate program that reads a Kinect and sends what it sees to lumap. When it dies, lumap throws its error text away and would say only "Kinect bridge stopped (exit code: 2)". It starts it again every 3 s for ever. Even that message is shown nowhere. Also: with both Kinect models attached it picks the wrong one, it does not know the Azure Kinect, it drops data from a sensor or version it does not know without a word, the hands it sends are not put through the scan's calibration and get mixed up with the webcam's hands, and it assumes the wall is 2.2 m away.

**Where it lives:** `KinectBridgeSupervisor` in crates/lumap-sources/src/live_input/os.rs (line 437), crates/lumap-vision/src/depth_input.rs, tools/lumap-kinect-bridge/ (Program.cs, KinectV2Backend.cs), crates/lumap-app/src/editor/live_camera_osc.rs. Line numbers above are the audit's.

**UI/UX:**
- Where: Rig workspace, the camera card, a line for the depth sensor.
- Words when it stops, with the bridge's own last line and a next step: "The Kinect helper stopped: <last line>. Check that the Kinect is plugged into a blue USB 3 port and has power, then **Try again**."
- It tries five times with growing waits, then stops and says "The Kinect helper would not start. lumap will not try again until you press Try again." One log line per try.
- A sensor or version it does not know: "This depth sensor is not one lumap knows" or "The Kinect helper is older than this lumap: install lumap again", named in the card, not dropped.
- Two Kinects: the card lists both and the person picks; the newer one is not taken silently.
- Hands from the Kinect are numbered apart from the webcam's hands and placed through the scan, or not sent at all until a scan exists ("Scan the room so lumap knows where the Kinect's hands are").
- The 2.2 m becomes the scan's own distance, or a labelled number the person can set.
- Nothing here may put a window or a message on the projector.

**Done looks like:** a test with a fake bridge that prints a line to stderr and exits: the camera card shows that line (UI test by its words); five tries and no sixth; a frame with an unknown sensor byte gives the named state; bridge hands keep their own index (a test with a webcam hand and a bridge hand at once). docs/rig/camera.md; CHANGELOG.md.

**Split when taken:** 1. Stderr, the words, backoff. 2. Unknown sensor and version named. 3. Hands' index and calibration. 4. Which Kinect, and the wall's distance.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
