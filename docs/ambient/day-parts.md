---
updated: 2026-12-21
related: [pieces.md, automations.md]
---
# Parts of the day

Show one thing in the morning and another at night.

**By the time of day.** Each piece has a choice beside it: *All day*, or one of eight parts
of the day: *Dawn* (5 to 7), *Morning* (7 to 10), *Midday* (10 to 13), *Afternoon* (13 to
16), *Golden hour* (16 to 18), *Dusk* (18 to 20), *Evening* (20 to 23) and *Night* (23 to 5).
A daylit room needs bolder, brighter pictures than the same room at dusk or after dark, so
put one for each on a surface and the clock picks; the swap happens on the hour, at once. A
part of the day with no piece of its own shows only the pieces marked *All day*, such as a
clock; with none of those either, the wall fades to black until the next part of the day that has
one. Any other hours can be written in the show file (`hours = { from = 6.5, until = 9.0 }`
on the piece; `until` may be past midnight).

## Look at another hour

*Preview an hour* under **Timing, style & daylight** draws the scene as it is at any hour in the
picture on your screen. The wall, the automations and the room lamp keep the real time.

## The room's clock

The scene, the automations, the lamp and the sun read one clock, the computer's, and follow summer
time the moment it changes. For a second or two after a start, while lumap asks the computer for
its time zone, a scene with parts of the day stays dark rather than show the wrong ones. If the
computer does not say, the card tells you that lumap does not know the local time, and it goes by
the last offset it was told.

## Follow the real sun

**Solar day parts.** Under *Ambient*, *Day parts* can stay on *Fixed hours* or switch to
*Follow real sun* (NOAA calculation from latitude/longitude or a timezone guess) so Dawn,
Golden hour, Dusk and Night move with today's real sunrise and sunset.

lumap needs to know roughly where you are. *Guess from timezone* works it out from this computer's
clock, which can be out by an hour. Type your own latitude and longitude for the right minute.

## See another hour now

*Preview an hour* shows how the scene looks at another time of day, without waiting for it: tick it
and drag *Hour* from 0 to 24. Untick it to go back to the real time.

## The day on one strip

Under **Ambient -> Timing, style & daylight**, the **Day strip** lays out your entire 24-hour
room rhythm along one interactive horizontal timeline (`Midnight -> Dawn -> Noon -> Dusk -> Midnight`):

- **Day parts and local sun markers:** Shows today's sunrise and sunset ticks alongside draggable
  day-part handles so you can tune Dawn, Morning, Midday, Afternoon, Golden hour, Dusk, Evening, and
  Night hours directly with undo support.
- **Evening wind-down and Sunrise Wake:** Shows the amber wind-down ramp, sleep window, and
  clickable *Sunrise Wake* indicator (wind-down end) together with **Focus mode** and chime quiet
  windows.
- **Piece bars and scrub preview:** Click any piece's active span or drag its start/end edge handles
  directly, or click/scrub along the ruler (`Click to peek at <hour>`) to preview the room at that
  moment with one-click reset back to live time.

Look crossfade duration (`Crossfade parts` minutes) smoothly blends transitioning ambient soundscapes
between day parts as the clock crosses boundaries.

## Last Light and bedside path light

Add **Last Light** from *Light* in Design (or control its wake time from the
[Bedside Nightstand Dock](../interactive/phone-remote.md#bedside-nightstand-dock)) for a calm sunset
climb up to bedtime, an optional faint floor night glow (capped safely below `15 %`), and a reversed
*Sunrise Wake* transition in the morning. When someone gets up after dark, the **Night stand-up path
light** rule preset ([Automations](automations.md)) or Nightstand Dock can bring up a dim warm amber
60-second glow over whatever is on the wall, the show or the ambient scene; choosing the floor or
doorway surfaces it lights is planned.

Last Light goes by the computer's local time, the same clock as the parts of the day, so its climb
comes at the bedtime you set wherever the room is and through summer time.

Once the projector Last Light is on has been scanned, its sunset follows the room: the shelves and
ledges the scan found stay lit longest, the highest last, while the plain wall darkens from the floor
up. Without a scan the light climbs a plain wall. With [presence](presence.md) on and a camera
watching, an empty room brings the evening forward: after half an hour with nobody seen the sunset
starts early, a minute earlier for every further empty minute, and it goes back to the clock as soon
as somebody comes in.
