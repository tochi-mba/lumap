---
id: presence-ignores-its-own-light
title: The camera looks for people, not for the moving picture lumap projects
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/motion.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/vision.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: []
added: 2026-12-15
---
What is wrong: **Presence sees the projector's own light. The sums seen in code; the effect
suspected.**
- `vision/motion.rs:MotionDetector::presence` compares the whole picture with a running average
  and takes off only the overall brightness. "Somebody is still here" needs a mean change of 0.03,
  about a third of one grey level in 255. A moving look or a phone's noise may hold the room awake
  for ever. The average also moves by a fixed share per frame, so a slow camera behaves
  differently from a fast one. The same thing is reported of a well known product: owners of
  Samsung's Frame say a slideshow that changes every few minutes keeps its motion timer from ever
  running out
  ([forum](https://eu.community.samsung.com/t5/tv/the-frame-will-not-turn-off-when-no-motion-is-detected/td-p/6527725)).
- The other side: with the wall dark in a dark room, the camera may see nobody at all, so nobody
  can wake it. "I cannot see" must not count as "empty".

The plan: Presence that ignores its own light.

**What:** The camera looks for people, not for the moving picture lumap itself projects.
**Why the user would notice:** The room rests when empty even with a moving look, and wakes for a
person.
**How:** Shrink the picture to about 160 wide. Take away the light lumap put there: pixels the
scan says the projector reaches are judged against the expected picture, the others against their
own slow background. Make the average go by seconds, not frames. Measure each pixel's own noise
for the first ten seconds and count only what stands well above it, in one patch of at least a
third of a percent of the picture. A picture too dark to judge gives *cannot see*, which holds the
last state. Let other signs count as somebody: a controller, the phone remote, hands. In Dark,
offer a faint floor glow so the camera can see whoever comes in. Replace the nine numbers with
*Less sensitive / Normal / More sensitive* and a live "I see someone" mark; keep the numbers under
*Fine tuning*.
**Files:** `vision/motion.rs`; `app/editor/live_camera.rs`; `session/vision.rs`;
`session/state/ambient_presence.rs`; `panels/steps/ambient/presence.rs`.
**Needs:** A scan for the best result.
**Risk and fallback:** With no scan, use only the second half (noise and patch size). Somebody
reading very still looks empty: keep rest gentle and dark late.
**Done when:** Tests with drawn frames: a moving look alone comes to rest; a small moving figure
wakes it; the same at 5 and 30 frames a second. On the rig: an hour with a moving look reaches
Dark.
**Size:** medium. **Value:** 4. **Sure:** 3.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
