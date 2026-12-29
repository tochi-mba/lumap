---
updated: 2026-12-29
related: [../design/looks.md, ../design/room-effects.md, ../reference/troubleshooting.md]
---
# Keeping made things safe

Every look, room effect, mask, game, or Wall app that someone makes passes through the same
output safety limits in lumap (`crates/lumap-core/src/made/safety.rs`, enforced before projector
presentation by `crates/lumap-render/src/output_safety.rs`). Built-in looks, layered films,
games, and the strobe pass through the same unified output stage (Decision D7). A made or shared
thing cannot turn these limits off or raise them.

## 1. Flash limit (at most 3 flashes a second)

Whole-frame brightness swings of `0.15` or more (`MIN_FLASH_STEP`) are tracked over a sliding
1-second window by `FlashLimiter` using local trough/peak hysteresis.

- At most **3 rising flashes** are allowed in any 1-second window (`MAX_FLASHES_PER_SECOND`,
  matching `PHOTOSAFE_FLASHES_PER_SECOND`).
- Tracking local troughs and peaks catches both hard square waves (including a 15-a-second strobe
  recipe) and smooth high-frame-rate triangle or sine ramps whose per-frame step is smaller than
  `0.15`.
- A slow single fade from dark to light counts as one rise and is left alone.
- When this limit acts, the maker sees **`softened: too fast a flash`** (`SOFTENED_FLASH_LABEL`)
  paired with its **"Why?"** note (`SOFTENED_FLASH_WHY`).
- On built-in strobes (`OutputOrigin::BuiltIn`), flashing faster than 3 Hz is gated behind an
  owner-only switch that is **off in every new show** (`SafetyPolicy::new_show()`) and displays:
  **"Faster flashing can trigger seizures in some people"** (`STROBE_RISK_WARNING`).
- A made or shared thing (`OutputOrigin::MadeOrShared`) can never enable that switch.

## 2. Large-area white cap

A dark room stays comfortable when large surfaces do not jump to full white.

- Luminance is measured with Rec. 709 weights (`rgb_luma`). On large frames lumap samples a
  deterministic `64 x 36` grid; frames of `4096` pixels or fewer are checked pixel by pixel.
- If more than **25%** of sampled pixels (`LARGE_AREA_SHARE`) exceed **`0.85`** luminance
  (`MAX_WHITE_LUMA`), `check_white_cap` scales the frame down to stay within `0.85`.
- Small bright highlights (25% of the frame or less) are left alone.
- When this limit acts, the maker sees **`softened: bright white area`** (`SOFTENED_WHITE_LABEL`)
  paired with its **"Why?"** note (`SOFTENED_WHITE_WHY`).
- The owner can lift this cap for a bright venue through `SafetyPolicy::with_owner_white_cap`
  on built-in outputs only. `SafetyPolicy::effective_for_origin(OutputOrigin::MadeOrShared)` and
  `SafetyPolicy::effective_for_made_thing()` always keep the cap on for made and shared things.

## 3. Eye patches (always on)

Eye patches (`EyePatchZone`) on any followed face are locked on inside `SafetyPolicy` and zeroed
directly by `OutputSafetyStage::apply_rgba`. There is no setting, venue switch, or made-thing
option that can turn them off.

## 4. Blackout obey

When blackout is active (`blackout = true` or `Scene::post.blackout`), `OutputSafetyStage`
immediately sets every pixel's RGB to `0` on that exact frame. `FlashLimiter::reset_for_blackout`
drops the brightness state to `0.0` while keeping recent rising-flash timestamps so toggling
blackout rapidly cannot strobe the wall when blackout lifts.

## 5. Frame-time guard

A slow shader or effect steps down rather than stalling the show (`FrameRateGuard`, default
budget **8 ms** per frame or built from active display refresh rates via
`FrameRateGuard::from_output_hz`, reusing `lumap_core::slow_looks::fastest_output_hz` and
`lumap_core::slow_looks::ease_dimensions`):

1. After **12 consecutive slow frames** (`SLOW_FRAME_TRIGGER`), lumap halves its resolution:
   *"This made thing was slow, so lumap halved its resolution."*
2. After **12 more consecutive slow frames**, lumap halves its resolution and rate:
   *"This made thing is still slow, so lumap halved its resolution and rate."*
3. Resetting the guard restores full resolution and frame rate.

## 6. Sandbox and execution bounds

Made and shared things are checked by `crates/lumap-core/src/made/sandbox.rs`
(`check_made_sandbox`, `check_time_bound`, `check_loop_bound`, `check_shader_size`):

- **Allowed inputs only:** a thing may receive only the `RoomInput`s declared in its file.
- **Blocked capabilities:** filesystem reads/writes, path traversal (`../`), network URLs and
  sockets, raw camera pixels, safety-override keys (such as `lift_white_cap`, `allow_fast_strobe`,
  `disable_eye_patches`, or `ignore_blackout`), and raw code keys on shared things.
- **Bounded work:** iterative non-recursive recipe scan capped at **8 levels**
  (`MAX_RECIPE_DEPTH`) and **512 items** (`MAX_RECIPE_NODES`), loop counts capped at **1024**
  (`MAX_LOOP_ITERATIONS`), shader source capped at **64 KB** (`MAX_SHADER_BYTES`), and finite
  execution time within the frame budget (`check_time_bound`).
