# Presence and the manual override

The ambient scene can follow who is in the room, the way a smart home's motion sensor runs its
lights, and it never fights a person who changes the room by hand.

## Presence

On the Ambient card, under the room switch, tick *Wake on camera motion*. lumap watches the
camera it already has open (the one on Rig's **Camera** card; it never opens a second stream) for motion over
the whole picture, and the badge beside the switch says what it decided:

- **Presence: Active**: somebody is there; the scene is as bright as it is set.
- **Presence: Greeting**: somebody just walked into a resting or dark room. The scene comes
  straight up to full for the *Greeting pulse* and then settles, so the room answers at once.
- **Presence: Resting**: nobody has moved for *Rest after quiet*. Only the clocks stay, at
  *Resting brightness* (a scene with no clock rests as a dim glow of everything). Its sounds
  go quiet with it.
- **Presence: Dark**: nobody for *Dark after quiet*. The pieces go black (the show under them
  stays away) to save the lamp, and the room lamp follows.
- **Presence: Manual only**: there is no fresh camera picture (none is set up, it would not
  open, or its pictures stopped coming for three seconds, as a phone webcam's do). Presence
  then decides nothing: the scene stays as bright as it is set and the room is run by hand.

It is debounced and has hysteresis, so a flicker never wakes a dark room and someone sitting
still is not dimmed on: waking needs motion over *Wake threshold* that lasts *Wake after
motion for*; once awake, motion over the lower *Stay threshold* keeps the room awake.
*Presence fade* is how long each change takes.

Presence decides what *Auto Between Shows* does as people come and go. *On Now* and *Off* are
choices by hand (below), and a running show always has the wall.

### Empty-room rules

While presence sees the room, every whole minute nobody is seen sends *Room empty* to the
rules, so a rule *Room empty 60 min* fires once per empty spell, an hour after the last
person left (and again only after someone has come and gone).

### When somebody stands in front of the projector

The picture lands on them, light in the eyes included. What lumap does about it depends on the
cameras:

- **No camera.** Nothing. The show plays on, and nothing can tell that anybody is there.
- **One camera**, the one on the **Camera** card. The projector's light is not turned off. With
  *Wake on camera motion* ticked, moving about keeps the ambient scene bright (or wakes it), which
  is more light, not less. A room effect that plays with shadows may draw in or round
  somebody's shadow on the wall; that is decoration, and the light on the person stays.
- **A second camera** whose role is *Second view*, scanned together with the projector, with
  *Eye-safe beam dimming with* that camera ticked on its card. The projector turns black where
  that camera sees somebody in the beam, and stays lit round them. The light there comes back
  about three seconds after nobody is seen, and later each time they turn out to be there still.
  If the camera stops, freezes, is turned, or falls more than a second behind, the whole
  projector goes dark until it can see again. Without the tick, or for a projector that was
  never scanned with that camera, it is the same as with one camera.

It is as late as the camera's picture: somebody who steps into the beam is lit until the camera
has shown them, half a second or more with a phone's. It does not cover what the camera cannot
see, and it has been tested with made-up pictures only, not yet with people in a real room. It is
a comfort and not a safety device: do not look into the lens. *Blackout* stops all of the
projector's light at once, with any cameras or none.

## The manual override

These are the room changed by hand: *On Now* or *Off* on the room switch, *Ambient
brightness*, an Atmosphere, a piece's opacity or visibility from a controller, and the
phone remote's Ambient button. Each starts a **Manual override** (only when something
automatic watches the scene: presence, pieces with hours of the day, or a rule with an ambient
action). While it holds, the line under the switch says *Manual override active* and:

- presence stops dimming, resting or darkening (it keeps watching underneath);
- rules may not change the ambient scene (their attempts are refused and logged);
- a scene with hours of the day stays at the hour it was taken over at.

It ends with **Resume Auto** (beside the line, on the phone remote's Room tab, which also
shows the line and what presence sees, `/ambient/resume`, or the switch set back to
*Auto Between Shows*), which also puts the switch back on *Auto Between Shows*; or by itself
once presence has seen an empty room for *Override ends after empty* (0 keeps it until
released by hand; without a camera it is never ended by itself). It is not saved: a restart
runs the room automatically.

## Addresses

| Address | Value |
|---|---|
| `/ambient/presence/enabled` | on or off |
| `/ambient/presence/motion_threshold`, `stay_threshold` | 0 to 0.5 (wake and stay thresholds) |
| `/ambient/presence/wake_secs` | seconds of motion before waking |
| `/ambient/presence/rest_after_secs`, `dark_after_secs` | seconds of quiet |
| `/ambient/presence/rest_level` | resting brightness, 0.05 to 0.9 |
| `/ambient/presence/fade_secs`, `greet_secs` | seconds |
| `/ambient/presence/override_expiry_secs` | seconds of empty room; 0 never |
| `/ambient/resume` | Resume Auto (a 0 is ignored) |
| `/ambient/override` | 1 takes the room over, 0 resumes |

OSC feedback sends `/ambient/presence/state` (`active`, `greeting`, `resting`, `dark`) when it
changes and `/ambient/override` (1 or 0) when the override starts or ends. The settings are
kept with the scene in the show and in `ambient-room.toml`.
