---
id: guests-see-when-the-camera-is-on
title: A mark that says the camera is on, why, and one click to turn it off
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/show_mode.rs, docs/rig/scan.md]
depends: []
added: 2026-12-15
---
This is about privacy, not about faults: whether a camera works is one-honest-camera-light. The
hub keeps a list of who is using a camera (Scan, Tracking, Recording, Preview, Content);
one-camera-desk uses the same list, so make it here.

The plan: The camera light.

**What:** A mark in the top bar whenever lumap uses a camera, with why, and one click to stop it.
**Why the user would notice:** Guests ask "is that thing filming?" The answer is on screen.
**How:** A pill, *Camera on*, in every workspace and in show mode, in the accent colour. It opens
a short list: "Watching for people, for Ambient. Following a hand, for Paint. Nothing is recorded.
Nothing leaves this computer." Each reason links to its place, and the list has one button, *Turn
the camera off*, which holds until it is turned on again and makes everything let go (the same release as when a camera stops).
When something really is recording, or numbers go to a game, or an assistant may ask for a
picture, the list says that instead: the words come from what is running, never from a fixed text.
The first time a feature needs the camera: one line, "This turns the camera on." On the wall,
optional and off at first: a small dot in a corner.
**Files:** the camera hub in `sources` (each request names its reason); `app/editor/live.rs`
(reasons from `watch_vision`); `app/editor/panels/shell.rs`, `show_mode.rs`; `docs/vision.md`.
**Needs:** nothing.
**Risk and fallback:** Two cameras: one pill, "2 cameras on".
**Done when:** A test turns on each feature that uses the camera and finds the pill and its
reason; with recording on, the words "Nothing is recorded" are gone; turning it off stops the
stream within a second.
**Size:** small. **Value:** 4. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.
