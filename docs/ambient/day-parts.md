---
updated: 2026-12-15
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
clock. Any other hours can be written in the show file (`hours = { from = 6.5, until = 9.0 }`
on the piece; `until` may be past midnight).

## Follow the real sun

**Solar day parts.** Under *Ambient*, *Day parts* can stay on *Fixed hours* or switch to
*Follow real sun* (NOAA calculation from latitude/longitude or a timezone guess) so Dawn,
Golden hour, Dusk and Night move with today's real sunrise and sunset.

lumap needs to know roughly where you are. *Guess from timezone* works it out from this computer's
clock, which can be out by an hour. Type your own latitude and longitude for the right minute.

## See another hour now

*Preview an hour* shows how the scene looks at another time of day, without waiting for it: tick it
and drag *Hour* from 0 to 24. Untick it to go back to the real time.
