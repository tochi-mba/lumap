---
updated: 2026-12-22
related: [room-switch.md, automations.md]
---
# Presence and the manual override

The room notices when somebody is there, and you can overrule it.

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
  stays away) to save the lamp, and the room lamp follows, keeping a faint floor glow (6%) so the
  camera can still see whoever walks in.
- **Presence: Cannot see**: the camera view is too dark or unavailable to judge presence. The
  room holds its last state instead of going dark by mistake.
- **Presence: Manual only**: there is no fresh camera picture (none is set up, it would not
  open, or its pictures have been away for 30 seconds). With no camera at all, presence decides
  nothing: the scene stays as bright as it is set and the room is run by hand.
- **Presence: Active (held)**, **Presence: Resting (held)** or **Presence: Dark (held)**: the
  pictures stopped after presence had some. That is a gap, below, and the room stays as it was.

When a scan is on the wall, presence subtracts lumap's own projected picture before looking for
people, and estimates the phone camera's exposure per frame, so a moving look or blinking clock
never wakes an empty room. An active hand, controller, or phone remote tap also shows **I see
someone** beside the badge and keeps the room awake. Pick **Less sensitive**, **Normal**, or
**More sensitive** directly on the card, or open *Presence fine tuning* for the individual timings and
thresholds.

Presence goes by movement, not by people: a television, a swaying curtain or a pet in the camera's
view counts as somebody, even on *Less sensitive*. Point the camera away from them. One camera is
read: an extra camera set to look at the people if there is one, else the show's main camera.

A scan or a position check needs the camera for itself. Presence then holds still: the quiet time
goes on from where it was once the camera looks at the room again.

A gap in the camera's pictures (a phone webcam that lags or freezes, a network camera that
reconnects) is never somebody arriving or leaving. While the pictures are away the room is
unknown: presence holds what it last knew, and neither the quiet time nor the empty minutes
count on. The first three seconds of pictures after a gap are not read, because a camera finding
its exposure shows motion nobody made. After that somebody who came in meanwhile wakes the room
as usual, once they have been seen for *Wake after motion for*. If the pictures stay away for
30 seconds the scene is drawn as bright as it is set, so a room is never left dark by a camera
that has gone, but presence still holds its state and the rules hear nothing until the camera is
back.

While the camera cannot tell, because its pictures stopped or are too dark, a line on the card says
when somebody was last seen and why: *Last seen 4 min ago. The camera's picture has stopped.*
"Cannot see" is never counted as "nobody is here".

lumap waits a moment before it believes a change, so a flicker never wakes a dark room and someone
sitting still is not dimmed on: waking needs motion over *Wake threshold* that lasts *Wake after
motion for*; once awake, motion over the lower *Stay threshold* keeps the room awake.
*Presence fade* is how long each change takes.

Presence decides what *Auto Between Shows* does as people come and go. *On Now* and *Off* are
choices by hand (below), and a running show always has the wall.

### Empty-room rules

While presence sees the room, every whole minute nobody is seen sends *Room empty* to the
rules, so a rule *Room empty 60 min* fires once per empty spell, an hour after the last
person left (and again only after someone has come and gone).

### When somebody stands in front of the projector

Presence never turns the projector's light off a person. A second camera can: see [When somebody
stands in the beam](../rig/beam-dimming.md).

## The manual override

These are the room changed by hand: *On Now* or *Off* on the room switch, *Ambient
brightness*, an Atmosphere, a piece's opacity or visibility from a controller, and the
phone remote's Ambient button. Each starts a manual override (only when something
automatic watches the scene: presence, pieces with hours of the day, or a rule with an ambient
action). While it holds, the line under the switch shows *Manual override active* and
*Yours until Evening* (naming whichever part of the day comes next), along with three choices
for when it ends:

- *Until Evening* (the default): ends by itself at the next part of the day where the scene
  changes (or the next part of the day for an all-day scene). If that next change is under
  30 minutes away, it holds until the part after instead.
- *For 2 hours*: holds the change for two hours, then returns to *Auto Between Shows*.
- *Until I say*: keeps the override until you release it or the room is empty.

While an override holds:

- presence stops dimming, resting or darkening (it keeps watching underneath);
- rules may not change the ambient scene (their attempts are refused and logged);
- the room clock never freezes: a bare touch of *Ambient brightness* changes only the
  brightness and lets the day's pieces keep moving (so dimming the wall at noon never skips
  the evening), whereas *On Now*, an atmosphere, or a piece edit pins the pieces chosen at
  that moment while the clock keeps running underneath.

It ends early with **Resume Auto** (beside the line, on the phone remote's Room tab, which also
shows the line and what presence sees, `/ambient/resume`, or the switch set back to
*Auto Between Shows*), which also restores any brightness held by hand and puts the switch back
on *Auto Between Shows*; or by itself once presence has seen an empty room for *Override ends
after empty* (0 skips empty-room early end). The active override and its end choice are kept
across restarts in `ambient-override.toml` beside `ambient-room.toml`, so relaunching lumap
does not undo it (and if its end time passed while lumap was closed, automation resumes on
launch).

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
