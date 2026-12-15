---
id: what-the-camera-should-see
title: One shared answer to 'what would the camera see if nobody were here?'
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/vision.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-vision/src/motion.rs, crates/lumap-vision/src/spots.rs, crates/lumap-vision/src/shadow.rs]
depends: []
added: 2026-12-15
---
This replaces the task presence-ignores-its-own-light and is the groundwork for
catch-a-still-shadow, projector-moved-seen-without-white and camera-checked-from-the-show: one
store of what was shown when, one fit for a phone that changes its exposure, one picture of what
should be there. camera-expectation-off-frame-loop (the same pictures drawn on a worker) is best
done in the same change.

What is wrong: **Presence watches lumap's own light. Seen in the code, and sums.** (audit-ambient
has this as its number 22, as a suspicion. These are the sums.)
- Evidence: `vision/motion.rs:20-37, 70-95` compares the whole picture with a running average.
  Nothing takes the projection away, and nothing pauses when lumap itself dims the wall.
- Sums, with the default settings, an empty room and the projection filling a quarter of the
  picture:
  - a still picture: the room rests after 180 s, then its own dimming reads as movement of 0.38 to
    0.45 against a threshold of 0.06. It wakes 2 seconds later and greets nobody. Every 3 minutes
    12 seconds, for ever; never *Dark*;
  - a blinking colon on a clock, covering 1 % of the picture, keeps the room awake for ever;
  - so does a slow look that changes by 10 levels out of 255.
- The average moves by a fixed share per frame, not per second: about 2 s of memory at 30 pictures
  a second, 13 s at 5.
- Zones have the same fault wherever the projection falls inside them.

What is wrong: **In a game the torch finder is not told what lumap shows. Path seen; the effect
suspected.**
- `live_camera.rs: spot_inputs` hands over the projected picture only for projectors with light
  painting. In Room Breaker, and when the companion follows people, the game's own bright ball can
  be taken for the torch.
- Fix: this task gives every user of the camera the same expected picture.

What is wrong: **The torch must be 1 to 400 pixels in a 1280x720 picture**
(`vision/spots.rs:19-21`). A phone torch pointed at the camera may bloom far larger and be thrown
away. Limits seen in the code; the effect suspected. Fix: size the limits from the picture, and
judge by "brighter than lumap could have made it".

The plan: Take our own picture away first.

**What:** One shared answer to "what would the camera see if nobody were here?", used by zones,
presence, torch and hands.
**Why the user would notice:** The room rests although the wall moves. Games stop chasing their
own ball.
**How:**
1. Keep the last 6 s of each projector's picture, grey, 160x90, 20 a second, with the time it was
   shown: 1.7 MB each.
2. For a camera picture, take the one shown *delay* ago and lay it through the scan's map: `black
   + (white - black) x shown`, as `vision/shadow.rs:24 expected` does.
3. Instead of one value, keep the lowest and highest over 100 ms either side and the neighbouring
   cells. That forgives small errors of time and place.
4. Phones change their exposure: fit one gain and one offset per picture, from the middle half of
   the cells so a person does not spoil it.
5. A cell differs when it is outside that range by more than its own noise. Those cells are
   "something in the room". Movement, zones, presence and the hand search read them instead of the
   raw picture. Outside the projector's reach, use a slow average that goes by seconds.
6. **Keep the delay fresh without test patterns:** slide the last 20 s of shown brightness against
   the camera's, 0 to 6 s in steps of 50 ms, in a few cells (keep those few numbers for 26 s).
   Take a new delay only when one fits clearly best. A still wall keeps the last one.
7. **Hand light:** while hands are wanted and the wall is dark, lift the area round the hand to at
   least a fifth of white. A hand cannot be found with no light on it.
8. A wall dimmed by lumap is expected, so it wakes nobody. Too dark to judge is *cannot see*, not
   *empty*.
**Files:** new `vision/expect.rs` (pure); `session/vision.rs`; `app/editor/live_camera.rs`
(`spot_inputs`, `shadow_inputs`); `vision/motion.rs`.
**Needs:** a scan. Build it once with the to-dos `catch-a-still-shadow` and
`camera-expectation-off-frame-loop`, which need the same store of shown pictures, and with the presence part at the end, which is this for presence alone.
**Risk and fallback:** With no scan, or a rig that moved, use the slow average and react less
easily. If the delay passes 6 s, say so and pause.
**Done when:** Tests with drawn pictures 1.5 s late: a moving look with nobody there gives no
movement and the room reaches *Dark*; a walking figure over it is found, also when the camera's
brightness steps by 30 %; the delay is found within 50 ms. Visible: the meters lie flat while the
wall moves.
**Size:** large. **Value:** 5. **Sure:** 4.

**Presence, on top of it** (kept from the task this replaces). Count only what stands well above
each pixel's own noise, in one patch of at least a third of a percent of the picture. Other signs
count as somebody too: a controller, the phone remote, hands. In Dark, offer a faint floor glow so
that the camera can see whoever comes in. Replace the nine numbers on the presence card with *Less
sensitive / Normal / More sensitive* and a live "I see someone" mark; the numbers stay under *Fine
tuning*. A picture too dark to judge gives *cannot see*, which holds the last state. Tests: the
same result at 5 and 30 pictures a second; a small moving figure wakes the room; on the rig, an
hour with a moving look reaches Dark.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.
