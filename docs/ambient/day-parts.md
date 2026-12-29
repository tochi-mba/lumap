---
updated: 2026-12-22
related: [pieces.md, last-light.md, automations.md]
---
# Parts of the day

Show one thing in the morning and another at night.

**Before you start:** you need an ambient scene with a [piece](pieces.md) or two.

## Give a piece its hours

1. In the **Ambient** workspace, find the piece under **Pieces on your wall**.
2. Open the menu on its card that says *All day*, and pick a part of the day.
3. Put a second piece on the same surface for another part of the day.

The eight parts:

| Part | Hours | Part | Hours |
|---|---|---|---|
| *Dawn* | 5 to 7 | *Golden hour* | 16 to 18 |
| *Morning* | 7 to 10 | *Dusk* | 18 to 20 |
| *Midday* | 10 to 13 | *Evening* | 20 to 23 |
| *Afternoon* | 13 to 16 | *Night* | 23 to 5 |

You should see its bar on the **Day strip** cover those hours.

One piece fades into the next in the last minutes before a part ends. *Day-part crossfade*, under
**Timing, style & daylight**, sets how long: 5 minutes at first, and 0 swaps them at once.

In a part of the day with no piece of its own, only the pieces marked *All day* show. If there are none, the
wall is dark until the next part that has one.

**Tip:** a daylit room needs a bolder, brighter picture than the same room after dark. Make one for each.

## Follow the real sun

Fixed hours are the same all year. *Follow real sun* moves dawn, golden hour, dusk and night with the
sunrise and sunset where you live.

1. On the **Day strip**, set *Day parts* to *Follow real sun*.
2. Press *Guess from timezone*, or type your own latitude and longitude for the right minute. The guess can
   be out by an hour.

You should see the day's sunrise and sunset in a line under it.

## See another hour now

*Preview an hour*, on the **Day strip**, shows the scene at another time in the picture on your screen.
Tick it, then drag the marker, or press the left and right arrow keys. Untick it, or press `Escape`, to go
back to now.

The wall, your automations and the room lamp keep the real time.

## The day on one strip

The **Day strip**, near the top of the left panel, shows the whole day from midnight to midnight.

- **The parts of the day.** There are pins for sunrise and sunset: click a pin to look at that hour.
- **A bar for each piece that has hours.** Click a bar to pick the piece, or drag an end to change its
  hours.
- **The evening wind-down.** Drag its ends to move its start and end hour.
- *Sunrise Wake (Last Light)*, where the wind-down ends and the room goes back to its day look.
- **The hours a clock may chime.** There is also a pin for each automation that runs at a set time.
- **The time now.** The marker you preview with is beside it, and the strip then says **Preview** and the hour.

## Last Light and bedside path light

**Last Light** is a light to fall asleep by. It goes down like a sunset by bedtime and comes up slowly in the
morning. The **Path light** is a dim amber glow for one minute, for when you get up in the night. Both have
their own page: [Last Light and the night](last-light.md).

## What happens in the morning and across restarts

- **Sleeping rooms stay asleep after a restart.** If the computer restarts during the night (for example at
  3:00), lumap keeps the room dark until the morning end hour rather than lighting the wall. The night card
  shows a line like *Asleep until 7:00. Wake it now*.
- **Morning eases in softly over one minute.** When the night schedule ends, a sleeping room fades back up
  gently over 60 seconds instead of jumping bright.
- **A wind-down switched on by hand ends in the morning.** When the real clock crosses the wind-down's end
  hour (7:00 by default), it turns itself off, clears the saved room state so a restart does not bring it
  back, and fades the brightness ceiling back up over the ramp duration instead of jumping. Looking at
  another hour with *Preview an hour* never ends it, and large clock jumps (such as computer sleep) are
  ignored.
- **Turning over in bed stays dark.** Motion inside a configured bed zone does not light the wall. By
  default, *Movement wakes the room at night* is off; when turned on, movement outside the bed zone brings
  up only a dim bedside path light, never the full-brightness greeting. You can add the **When someone gets
  up at night, light the way softly** card in [Automations](automations.md#starting-from-a-blueprint) when
  a camera is set up (without a camera it appears under *More ideas* saying *Needs a camera*). It never
  fires by day, during a live show, or under Blackout.
- **Night timers wait until morning.** Countdown pins that come due during quiet hours or while the room is
  asleep hold silently until the morning.

## If it goes wrong

- **The wall is dark at some hours:** no piece is set for that part of the day. Mark one *All day*.
- **The hours are wrong:** lumap goes by this computer's clock, and follows summer time by itself. If
  the computer does not say what time it is, the line under the room's switch says so.
- **The wall is dark for a second after a start:** lumap waits until it knows the local time, so that it
  never shows the wrong part of the day.

## In the show file

Any hours can be written by hand: `hours = { from = 6.5, until = 9.0 }` on the piece. `until` may be past
midnight.

## Related

- [Dim the room in the evening](room-behaviors.md#dim-the-room-in-the-evening)
- [Automations](automations.md)
