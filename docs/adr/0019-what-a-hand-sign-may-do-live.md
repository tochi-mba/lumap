# 0019: What a hand sign may do live

## Status

Accepted (2026-12-25)

## Context

Hand signs read from a live camera can fire quickly and accidentally: a hand raised while
talking or moving past a sensor can trigger mapped camera controls or automation rules. Before
this decision:

- Older show files could still map a hand sign to start a recording or fire a recording
  automation, even though Camera Learn refused new recording ties.
- Any hand sign could black the wall out without an explicit opt-in.
- A hand sign or zone mapped to `/show/blackout` as a switch (or coerced fader) sent `false`
  whenever its reading dropped below `0.5`, which could lift a Blackout that a person had
  pressed with `B`.
- Stopping the camera, switching hands off, or teaching a new control could either strand a
  sign-held Blackout or unexpectedly lift a person-pressed one.
- Operators had no single switch or key (`H`) in a live show to turn hand signs off without
  touching camera zones or Blackout.

## Decision

1. **No hand sign ever starts a recording.**
   Recording can only be started by a person at the computer (keyboard `R` or the Recording
   card) or from the owner's phone link. Existing saved camera ties or hand-gesture automation
   rules that target `/record/start`, `/record/toggle`, or `/record/active` stay blocked at
   runtime and show a one-time plain message: *"Hand signs no longer start a recording. Use R or
   the Recording card."*

2. **Blackout by hand sign requires explicit opt-in.**
   A new show defaults `camera.hand_signs_may_blackout` to `false`. The checkbox *"A hand sign
   may black the wall out"* controls it on the Camera card. When opening an older show file that
   omits the field and already has a hand-sign blackout tie or hand-gesture blackout rule, lumap
   turns the flag on automatically so existing shows do not change silently.

3. **No hand sign may switch hands back on.**
   A gesture tie or hand-gesture rule targeting `/camera/hands = true` is ignored, so once an
   operator turns hands off, only a person (the **Hands off** pill, `H`, or a direct parameter
   change) can turn them back on.

4. **Blackout ownership is explicit and fail-safe.**
   `BlackoutHolders` tracks which camera keys currently hold Blackout on alongside
   `Editor::blackout_epoch` (bumped on every change to `project.blackout`):
   - A key joins only when it turns Blackout on or joins another camera holder; it never joins
     a person-pressed Blackout.
   - A holder releases only when its reading drops below `RELEASE_AT` (`0.35`), never on a dip
     to `0.45`, and Blackout lifts only when the last holder releases at the same epoch.
   - Release tracking continues even while camera learn is active.
   - Stopping the camera lifts only a camera-held Blackout and disarms keys still held on
     return.
   - Switching hands off drops gesture holders without lifting Blackout and disarms gestures
     still held when hands return.
   - Mapping `/show/blackout` as a fader is disallowed in the UI and coerced to switch semantics
     when reading older show files (both camera and MIDI).

5. **Camera zones are unchanged.**
   Motion zones are not hand signs and continue to work when hands are turned off.

## Consequences

- Operators can rely on `B` always working and never being undone by a passing hand or camera
  disconnect.
- A live show has one visible control (**Hands on** / **Hands off**, shortcut `H`) to silence
  hand signs immediately without losing Blackout or zone triggers.
- Shows that relied on a hand sign starting a recording must switch to `R` or the Recording
  card; the message tells the operator once instead of failing silently.
