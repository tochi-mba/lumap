---
updated: 2026-12-30
related: [../design/looks.md, ../design/room-effects.md, ../reference/troubleshooting.md]
---
# Keeping made things safe

Every look, room effect, mask, game, or Wall app that someone makes passes through the same
output safety limits in lumap before it reaches a projector. Built-in looks, layered films,
games, and the strobe pass through the same unified output stage. A made or shared
thing cannot turn these limits off or raise them.

## 1. Flash limit (at most 3 flashes a second)

Whole-frame brightness swings of `0.15` or more are tracked over a sliding 1-second window using
local low-to-high peaks.

- At most **3 rising flashes** are allowed in any 1-second window.
- Tracking local troughs and peaks catches both hard square waves (including a 15-a-second strobe)
  and smooth high-frame-rate triangle or sine ramps whose per-frame step is smaller than `0.15`.
- A slow single fade from dark to light counts as one rise and is left alone.
- When this limit acts, the maker sees **softened: too fast a flash** paired with its **Why?**
  note.
- On built-in strobes, flashing faster than 3 Hz is gated behind an owner-only switch that is off
  in every new show and displays: **Faster flashing can trigger seizures in some people**.
- A made or shared thing can never enable that switch.

## 2. Large-area white cap

A dark room stays comfortable when large surfaces do not jump to full white.

- Brightness is measured with Rec. 709 weights. On large frames lumap samples a deterministic
  `64 x 36` grid; frames of `4096` pixels or fewer are checked pixel by pixel.
- If more than **25%** of sampled pixels exceed **`0.85`** brightness, lumap scales the frame down
  to stay within `0.85`.
- Small bright highlights (25% of the frame or less) are left alone.
- When this limit acts, the maker sees **softened: bright white area** paired with its **Why?**
  note.
- The owner can lift this cap for a bright venue on built-in outputs only. Made and shared things
  always keep the cap on.

## 3. Eye patches (always on)

Eye patches on any followed face are locked on and zeroed directly before output. There is no
setting, venue switch, or made-thing option that can turn them off.

## 4. Blackout obey

When blackout is active, every pixel is immediately set to black on that exact frame. The flash
tracker drops its brightness state to `0` while keeping recent rising-flash timestamps so toggling
blackout rapidly cannot strobe the wall when blackout lifts.

## 5. Frame-time guard

A slow shader or effect steps down rather than stalling the show (default budget **8 ms** per
frame, tuned from the active display refresh rate):

1. After **12 consecutive slow frames**, lumap halves its resolution:
   *"This made thing was slow, so lumap halved its resolution."*
2. After **12 more consecutive slow frames**, lumap halves its resolution and rate:
   *"This made thing is still slow, so lumap halved its resolution and rate."*
3. Resetting the guard restores full resolution and frame rate.

## 6. Sandbox and execution bounds

Made and shared things are checked before running:

- **Allowed inputs only:** a thing may receive only the room inputs declared in its file.
- **Blocked capabilities:** filesystem reads and writes, path traversal (`../`), network URLs and
  sockets, raw camera pixels, safety-override keys (such as `lift_white_cap`, `allow_fast_strobe`,
  `disable_eye_patches`, or `ignore_blackout`), and raw code keys on shared things.
- **Bounded work:** iterative recipe scans capped at **8 levels** and **512 items**, loop counts
  capped at **1024**, shader source capped at **64 KB**, and finite execution time within the
  frame budget.
