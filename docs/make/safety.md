---
updated: 2026-12-26
related: [../design/looks.md, ../design/room-effects.md, ../reference/troubleshooting.md]
---
# Keeping made things safe

Every look, room effect, mask, game, or Wall app that someone makes passes through the same
output safety limits in lumap (`crates/lumap-core/src/made/safety.rs`). A made or shared thing
cannot turn these limits off or raise them.

## 1. Flash limit (at most 3 flashes a second)

Whole-frame brightness swings of `0.15` or more (`MIN_FLASH_STEP`) are tracked over a sliding
1-second window by `FlashLimiter`.

- At most **3 rising flashes** are allowed in any 1-second window (`MAX_FLASHES_PER_SECOND`).
- When a source tries to flash faster, including a 15-a-second strobe recipe, lumap holds the
  brightness steady until an earlier flash falls outside the 1-second window.
- When this limit acts, the maker sees **`softened: too fast a flash`** (`SOFTENED_FLASH_LABEL`).
- On built-in strobes, flashing faster than 3 Hz is gated behind an owner-only switch that is
  **off in every new show** and displays:
  **"Faster flashing can trigger seizures in some people"**.
- A made or shared thing can never enable that switch.

## 2. Large-area white cap

A dark room stays comfortable when large surfaces do not jump to full white.

- If more than **25%** of pixels (`LARGE_AREA_SHARE`) exceed **`0.85`** luminance
  (`MAX_WHITE_LUMA`), `check_white_cap` scales the frame down to stay within `0.85`.
- Small bright highlights (25% of the frame or less) are left alone.
- When this limit acts, the maker sees **`softened: bright white area`** (`SOFTENED_WHITE_LABEL`).
- The owner can lift this cap for a bright venue through `SafetyPolicy::lift_white_cap`. Even
  then, `SafetyPolicy::effective_for_made_thing()` keeps the cap on for made and shared things.

## 3. Eye patches (always on)

Eye patches on any followed face are locked on inside `SafetyPolicy`. There is no setting, venue
switch, or made-thing option that can turn them off.

## 4. Frame-time guard

A slow shader or effect steps down rather than stalling the show (`FrameRateGuard`, default
budget **8 ms** per frame):

1. After **12 consecutive slow frames** (`SLOW_FRAME_TRIGGER`), lumap halves its resolution:
   *"This made thing was slow, so lumap halved its resolution."*
2. After **12 more consecutive slow frames**, lumap halves its resolution and rate:
   *"This made thing is still slow, so lumap halved its resolution and rate."*
3. Resetting the guard restores full resolution and frame rate.
