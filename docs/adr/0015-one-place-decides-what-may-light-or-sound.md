# 0015: One place decides what may light or sound at night

- **Status:** Accepted
- **Date:** 2026-12-22
- **Related todo / PR:** `night-gate-and-quiet-hours`

## Context

The evening wind-down, a sleeping room, Focus and Presence each dim or mute some things, and each
place that lights the wall asked some of them. A toast is painted over the finished picture, so
nothing dimmed it at all; a rule's flash was full unless the wind-down was on; a controller blinked
at full light at any hour.

## Decision

- `lumap_core::quiet::room_allows(kind, moment)` is the one decision: pure, a share of full light
  or sound for each `RoomKind` at a `RoomMoment`. Its two table tests are its specification.
- `lumap-session`'s `state/quiet.rs` is the only code that makes a `RoomMoment`. Every place that
  lights or sounds asks through it, and it writes the words said at the thing that was held.
- Light in the quiet is the mean light of the brightest projector's picture, never under
  `QUIET_FLOOR` (0.12). It is read twice a second from a 32 x 18 render, only while something is held.
- A held flash is a wash (normal blend), not added light: nothing under it can end up brighter than
  the brighter of the two.
- Safety is by source (`focus_config().is_safety_source`), never by words, as everywhere else.
- Quiet hours are on in every show, old ones too, and need no schema bump: a serde default.

## Alternatives

- Turning the evening wind-down on at night by itself: it changes the colours of what somebody
  chose to look at, and a toast and a lamp do not pass through it.
- Dropping what comes at night: then nobody knows why a flash did not come. It is held, and says so.

## Consequences

- Something new that lights or sounds by itself gets a `RoomKind`, a row in both tables, and asks
  `light_allowed` or `is_silent`.
- A test build keeps no quiet hours until it holds a clock (`fixed_clock_secs`), or the tests would
  give another answer at night.
- Blackout stays black for everything, a safety alert too.
