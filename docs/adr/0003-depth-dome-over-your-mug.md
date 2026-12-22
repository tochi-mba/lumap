# 0003: Dome over Your Mug (Glass Dome, Seasonal Snow Physics, and Shake Wiring)

- **Status:** Accepted
- **Date:** 2026-12-18
- **Related todo / PR:** `depth-dome-over-your-mug`

## Context

"Dome over Your Mug" encloses a real physical object (such as a mug on a shelf or table) in a
projected glass dome with snow, gold dust, petals, or ash swirling inside and settling along the
object's real top edge. Key constraints:

1. **Schema stability:** `SCHEMA_VERSION` must stay unchanged so existing `.lumap.toml` show files
   round-trip without migration.
2. **Shiny-table glare:** Projecting a glowing wooden base below the object's ledge throws specular
   glare onto the wall from glossy tables.
3. **Works without a 3D scan:** Users who only corner-pin or outline their mug surface (plus
   optional pins) must get the full dome and top-edge drift without requiring a depth scan.
4. **Low-latency shake (`<= 0.1 s`):** Shaking a motion-capable game controller (or clicking *Shake
   dome*, firing a rule, or passing a hand through the dome) must throw settled flakes back into
   swirl within a tenth of a second.

## Decision

1. **Persistence in `Project::extra["snow_dome"]` (`lumap-core/src/snow_dome.rs`):**
   Each dome attaches to a target surface (`object`) via a full-frame `BlendMode::Add` overlay
   surface layered just above `object` (`z = target.z + 1`), storing `SnowDomeSettings`
   (`object`, `dome_scale` in `1.2..=2.5` default `1.6`, `falls`, `shake_with_controller`,
   `matte_surface`, and transient `shake_nonce`) in `Project::extra["snow_dome"]`. Parameter
   patches at `/source/<id>/{dome_scale,falls,shake_with_controller,matte_surface,shake}` route
   through `Project::apply_patch`, allowing IFTTT `RuleAction::Param` rules, OSC, and UI buttons
   to drive and shake the dome without altering `RuleAction` or `SCHEMA_VERSION`.
2. **3D-in-2D Dome Simulation (`lumap-vision/src/physics/snow_dome.rs`):**
   Particles carry `(x, y, z)` in `[-1, 1]` inside an analytical ellipsoid centered over the
   mapped polygon's base (`base_y`) with headroom guaranteed above the object's upper corners even
   at `dome_scale = 1.2`.
   - Containment is enforced on every `1/120 s` sub-step (`dx^2 + dy^2 <= 1`, `y <= base_y`).
   - Behind-object flakes (`z < 0`) are occluded inside the object mask; front-crossing flakes
     (`z >= 0`) receive a brightness boost; top-edge settling samples the real mapped polygon's
     upper contour (plus optional pins and scan edges) and drifts gently along sloped rims.
   - Unless `matte_surface` is true, the warm wooden foot is clipped strictly to `y <= base_y`
     (wall side only) and the glass rim is kept thin (`~1.2-2.4 px`).
3. **Session Runtime (`lumap-session/src/room/snow_dome.rs` & `room.rs`):**
   `SnowDomes` syncs inside `room::Runtime::sync`, forwarding `Editor::local_hour()` (or
   `preview_hour`), `PadMotion::shakes` (fed by `ShakeDetector` in `lumap-core/src/rules/shake.rs`
   via `Editor::watch_shake`), live musical bar energy/beats, hand cursors, and camera shadow hits
   into `SnowDomeSource`. `lumap-app/src/editor/live_gamepad.rs` keeps gamepad polling active
   whenever any dome has `shake_with_controller = true`.

## Alternatives Considered

- **Adding a new `RoomEffect` variant:** Rejected because `RoomEffect` is full-wall and
  exhaustively matched across autoshow, companion, and preview suites; `Project::extra` +
  `SnowDomes` mirrors `HiddenStripLights` while targeting an individual object surface cleanly.
- **Adding a dedicated `RuleAction::ShakeDome` variant:** Rejected in favor of
  `/source/<id>/shake` through `RuleAction::Param`, avoiding cross-crate rule UI churn while
  remaining compatible with existing IFTTT rules, OSC, and MIDI.

## Consequences

- Existing show files remain forward/backward compatible with `SCHEMA_VERSION = 2`.
- All dome physics and rendering run deterministically on CPU with zero `unsafe` code and zero
  platform-specific `cfg` branches.
- Any new UI labels added for the dome inspector must remain listed in `docs/ordinary-names.txt`.

## Amended 2026-12-22

- The source in the project was a full-frame white solid that only the running app replaced, so
  `lumap render` and a show whose object was gone lit the whole wall. It is transparent black now
  (`lumap-core/src/stand_in.rs`), opening an older show turns it black without a schema change,
  colour addresses do not reach it, and a dome without its object draws nothing. Hidden Strip
  Lights had the same fault and are held to the same rule.
- A flake lives in the round of the dome (`u` across, `z` toward you, `v` up) instead of in
  pixels, and what rests is drawn as one drift. Scan edges no longer catch snow: they also run
  through wallpaper and shadows, and snow lay in mid-air.
- The dome gives at most a set share of the light of a white wall (`draw::MOST_LIGHT`).
