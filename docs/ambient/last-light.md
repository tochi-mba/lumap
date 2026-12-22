---
updated: 2026-12-22
related: [day-parts.md, room-behaviors.md, ../interactive/phone-remote.md]
---
# Last Light and the night

Fall asleep by a light that goes down like a sunset, and find your way in the dark.

**Before you start:** you need a mapped wall. A [scan](../rig/scan.md) of it makes the sunset much
nicer: the light then goes down your real shelves.

## Put up Last Light

1. In **Design**, open the Library and press the **Last Light** tile, under Light.
2. In its settings, choose when the evening ends. *Clock* is dark at the time you set. *Real sunset*
   starts to go down when the sun sets outside.
3. Set *Takes (min)*: how many minutes it takes to go down.
4. For a slow morning, turn on *Wake me* and set the time it should be all the way up.
5. Set *Night glow (%)*: a small amber light through the night, at most 15 %.

You should see six small pictures of tonight, each with its hour. They are only pictures: they do not
change the wall.

## What it does through the night

- **By day:** it is a soft wash of light.
- **In the evening:** it goes down. On a scanned wall it darkens from the floor up, and the highest shelves
  hold the last of the light.
- **At night:** it stays dark, but for the night glow.
- **In the morning:** it comes up in time for *Wake me*. Without that, it waits for sunrise or 08:00,
  whichever is later.
- **It never jumps.** After a start, a change or a show, the light comes up over a minute.

With [presence](presence.md) on, an empty room brings the evening forward: in the three hours before its
time, half an hour with nobody seen starts the sunset. When somebody comes in, the light is back within a
minute.

With *Evening wind-down* on as well, the two make one night, and the wall is not dimmed twice.

## The Path Light

The Path Light is a dim, warm glow over whatever the room shows. It lasts 60 seconds.

Open the [Bedside Nightstand Dock](../interactive/phone-remote.md#bedside-nightstand-dock) on your phone
and press its Path Light button.

**Note:** choosing which floor or doorway it lights is planned. So is a card in Automations that turns it on
when you get out of bed: today no control in lumap adds that rule.

## When a show has the wall

The wind-down, its sleep and the Path Light belong to the room, not to a show. While you are live they work
only while the ambient scene has the wall.

- **A show is left alone.** It is not warmed, dimmed or put to sleep, also when the wind-down is on. The
  card then says *Wind-down: On, waiting for the show to end*.
- **A show wakes a sleeping room.** It has the wall at once, at its own brightness.
- **The scene comes back gently.** It is as warm and dim as the evening has it, from the first moment. The
  room falls asleep only when its stillness time has passed again.
- **A game stays lit.** Its picture is never put to sleep while somebody plays. It counts as played for two minutes
  after the last input.
- **Blackout stays black.** The Path Light does not lift it.

Somebody at the computer, on the phone or at a controller starts the stillness time again, even when no
camera sees them. Notifications, automations and the companion do not.

## If it goes wrong

- **The settings are grey:** you are live. Last Light goes on by the clock, and you can change it after.
- **The sunset comes at the wrong time:** without your own place it is guessed from the time zone. Set your
  place: see [Follow the real sun](day-parts.md#follow-the-real-sun).
- **It is not on the wall:** the card says that it is on no surface. Press its tile again.

## Related

- [Dim the room in the evening](room-behaviors.md#dim-the-room-in-the-evening)
- [Quiet hours](room-switch.md#quiet-hours)
- [OSC addresses](../reference/osc.md#ambient), for `/ambient/last_light` and the Path Light
