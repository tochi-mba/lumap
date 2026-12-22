---
updated: 2026-12-22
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
[Bedside Nightstand Dock](../interactive/phone-remote.md#bedside-nightstand-dock)) for a light to fall
asleep by: a soft wash by day, a sunset that goes down by bedtime, a small amber night glow (`15 %` at
most) and a slow morning. When someone gets up after dark, the **Night stand-up path
light** rule preset ([Automations](automations.md)) or Nightstand Dock can bring up a dim warm amber
60-second glow over whatever the room has on the wall; choosing the floor or doorway surfaces it
lights is planned.

### When a show has the wall

Evening wind-down, its sleep and the Path Light belong to the room, not to a show. Live, they apply
only while the ambient scene has the wall, whether *Auto*, *On Now* or the start of the room put it
there. A scene that fades in over a show has it once the show is gone from under it. That is how a
room started with the computer spends its evening, so it warms and dims, falls asleep after the
stillness you set, and shows the Path Light.

Anything else that is live is a show, and the night leaves it alone: no warming, no dimming, no sleep
and no glow, even with the wind-down switched on by hand. That covers a running cue list, a list held
on its last cue, a show of one cue, a song of the show, a show you play by hand with no cues, and a
look with no ambient scene. While it waits, a wind-down that is on says *Wind-down: On, waiting for
the show to end*, and the Nightstand Dock's Path Light says *Not during a
show*. Once the ambient scene comes back by itself after a show, the room has the wall again. While
you edit, the night shows on the wall, except while an effect is being tried on it or the cue list or
a song of the show plays.

- **A show that starts over a sleeping room:** the night lets go at once. Master and Blackout are
  exactly as the show sets them, and nothing of the show is dimmed. The scene that leaves keeps the
  brightness and the warmth the night gave it, so it never flashes up, and a Path Light that was on fades out unseen.
- **A show that gives the wall back:** the ambient scene comes in as warm and as dim as the evening has
  it, from its first frame. While you edit, the night comes back over five seconds, never at a jump. The room falls asleep only once its stillness time has passed
  from then, settling into the dark over 15 seconds as usual.
- **Somebody working the room:** a click or a key in lumap or in a projector's window, a change from
  the phone or its Nightstand Dock, a MIDI control, or an OSC message that moves something of the show
  starts the stillness time again, even when no
  camera sees anybody. A fader a controller sends again and again without moving it,
  notifications, other OSC messages, camera zones, rules and the companion do
  not, and neither does asking for the Path Light from the phone: the room sleeps on under it.
- **Asleep until the morning:** a room that falls asleep inside the wind-down's hours (21:00 to 7:00
  unless you changed them) stays asleep until they end. Somebody turning over in bed or crossing the
  room does not light the wall; *Wake room* on the **Evening wind-down** card does. Turn on *Movement wakes the room at night* under *Wind-down schedule* on the **Evening wind-down** card (`/ambient/night/movement_wakes 1`)
  and movement gets the dim Path Light for a minute, never the whole wall. Somebody working the room
  (see above) still wakes it in two seconds. By day, movement wakes a sleeping room as before.
  An automation you added that turns the Path Light on when somebody moves (*Night stand-up path light*)
  still does, whatever that switch says; the card names it.
- **The morning:** when the hours end, the wall comes up over a minute, not at once. A *Wake me* time you
  set for Last Light always wakes the room, before the hours end too: the wall comes up over a minute
  from that time, though nobody is seen, and the room does not fall asleep again for an hour.
- **A restart in the night:** the room remembers on this computer that it is asleep and until when, so
  a computer that restarts at 3 am comes back with a dark wall, whatever the show and however lumap is
  started. See
  [Keep the room running](after-a-restart.md).
- **Countdowns:** a countdown pin that comes due while the room is asleep, or while the computer is off in
  the night, rings in the morning. Each rings once, however often lumap restarts.
- **The bed:** the room sleeps on somebody lying still in the camera zone that is the bed. Tick
  *This is the bed* under the zone on the *Camera* card (Perform, the **Control** tab), whatever the zone
  is called. Until you do, a zone with *bed* or *sleep* in its name counts as the bed.
- **Games:** a game's picture never goes dark for the night, and a live game is not warmed or dimmed
  either. While you edit, a wind-down switched on by hand still warms and dims it. A built-in game counts
  as being played for two minutes after its last input, and the room can count as asleep once nobody plays it.
- **Blackout:** a Blackout you press always stays black, Path Light or not.

Last Light goes by the computer's local time, the same clock as the parts of the day, so its evening
comes at the bedtime you set wherever the room is and through summer time. Its card, in the library
while the show has a Last Light, says what tonight will be in real times and shows it in six small
pictures. They are only pictures: looking at them never changes the wall.

- **The evening:** with *Clock*, it is dark at the time you set and starts to go down *Takes* minutes
  before. With *Real sunset*, it starts when the sun sets outside. Without your own place the sunset is
  guessed from the time zone, and where the sun does not set today it counts as 18:00; the card says
  which.
- **The night:** it stays dark, but for the night glow. Without *Wake me* it never brightens before
  sunrise or 08:00, whichever is later, and then takes as long as the sunset did. A bedtime after
  01:00, or one by day, has its morning seven hours later at the earliest.
- **Wake me:** the light starts to come up *Takes* minutes before the time you set, and is all the way
  up at that time. In a room that Evening wind-down put to sleep, the wall stays black until that time and
  then comes up.
- **No jumps:** after a start, a change of the settings, an hour looked at or a show, the light comes up
  over a minute from the dark, never at once.

Once the projector Last Light is on has been scanned, its sunset follows the room: the plain wall
darkens from the floor up, and the shelves and ledges the scan found hold the last of the light, the
highest longest. Without a scan the light goes down a plain wall, over the whole time. With
[presence](presence.md) on and a camera watching, an empty room brings the evening forward: in the three
hours before its time, half an hour with nobody seen starts the sunset. When somebody comes in, the
light is back to the clock's within a minute.

Last Light in a live show goes on by the clock, and its settings are locked. With
[Evening wind-down](#the-day-on-one-strip) on as well, the two make one night: the wall is never dimmed
twice, and when the wind-down has put the room to sleep, the light waits and then comes up from the
dark. The [OSC addresses](../reference/osc.md#ambient) under `/ambient/last_light` set its times.
