---
updated: 2026-12-22
related: [first-evening.md, atmospheres.md, room-behaviors.md, presence.md]
---
# The ambient scene

Leave something good on the wall when no show runs, and say when it plays.

The ambient scene is what the room shows between shows: a clock on the round lamp, a slow look on the
doors. Its card is at the top of the **Ambient** workspace's left panel. Perform has the same switch in
a folded section named **Room ambient**. If you have no scene yet, start with
[Make the room look good when nothing is on](first-evening.md).

## The switch

One switch at the top of the card decides who has the wall.

| Choice | What it does |
|---|---|
| *On Now* | The scene is on the wall now, until you switch it or press GO. The `A` key does the same |
| *Auto Between Shows* | While you are live, the scene comes by itself whenever the room is quiet |
| *Off* | The scene stays away until you ask for it. The wall shows the show's picture |

*On Now* works while you edit too. It is grey while the scene has nothing to show.

*Keep the scene off*, under **Timing, style & daylight**, holds the scene away even when the room is
quiet, until you untick it.

## When it plays

With *Auto Between Shows* on and lumap live:

- **It comes by itself.** The room has to be quiet for *Comes back after* (20 seconds at first). It fades
  in over *Fades in over* (3 seconds at first).
- **It goes away.** Within a second of GO the show plays.
- **It comes back.** It waits for the cue list to run out or be stopped. A list you step by hand keeps the room
  until its last cue.
- **When you go live:** it comes up at once.
- **Blackout is black.** Always.

A scan, a check or a test pattern borrows the wall and gives it back. A calibration overlay sends the
scene away while it is up.

### Black, not the last show

While the scene has the room, the show's last picture does not come back by itself. If the scene has
nothing to draw, the wall is dark, and the line under the switch says why:

- nothing is set for this hour,
- every piece is hidden, or
- the scene's brightness is at 0.

*Off* brings the show's picture back. To keep that picture as a background, press
**Use what is on the wall**: it becomes part of the scene.

### Its own brightness

*Scene brightness* is the scene's level. Perform and the phone call the same thing
*Ambient brightness*. The show's master and its cues do not touch it, so a show that ends dark still
hands over to a lit room.

## Quiet hours

Between 23:00 and 7:00 nothing bright and nothing loud comes by itself, so a doorbell rule or a photo
sent from a phone does not light a dark bedroom white. This is on in every show until you turn it off.

To change it, open **Evening wind-down** under **Room behaviors**. *Quiet hours* turns it on or off, and
*Quiet from* and *Quiet to* set the times.

| What comes | In the quiet hours |
|---|---|
| A rule's flash, a notification, the companion's card, something cast to the wall | Held to about the brightness the wall already has. On a black wall it is a faint glow |
| A controller's or a lamp's flash | Dim, and steady instead of blinking |
| Sounds, a controller's buzz, the companion's voice | Off. The companion answers in writing |
| The check that lights the wall white | Waits until the hours are over |
| A safety alert | As it is, unless you blacked the wall out |

- **It says so.** The line under the switch says until when it is quiet and what was held last. In the
  morning a line gives the number, and **Got it** clears it. See
  [What you missed](notifications.md#what-you-missed).
- **For one night.** **Lift it for tonight** lets everything through until the hours end. **Quiet again**
  takes that back.
- **Let one thing through.** *Let through* offers the doorbell and whatever else your rules listen for.
- **Safety alerts are never held.** They are the sources you tick or type yourself under *Safety alert sources* on the Focus card, and nothing is ticked by itself: see
  [Safety alerts](notifications.md#safety-alerts-and-private-notifications).
- **A show has the room.** Nothing is held while a show runs, while a game is played, or after you press
  *On Now* during the hours. A scene left on since the evening does not count.
- **A sleeping room is quiet.** That is at any hour, also at noon. A safety alert, or the one thing
  you let through, wakes it.
- **In the morning:** the light comes back over a minute. A countdown you set still rings, and a sound
  that already plays, such as rain, plays on.

The times go by the clock of this computer. While lumap does not know the local time no hours are kept,
and the line says so.

## If the projector is knocked

lumap can check about every ten minutes whether the picture still lands where it was scanned. It is off at first,
because it lights the wall white for a moment. See [If the projector is knocked](position-check.md).

## Room behaviors

Under **Pieces on your wall** is a list of things the room can do by itself. Each is one line while it is
off, and opens when you turn it on. Most are off until you want them.

| Card | What it does |
|---|---|
| *Wake on camera motion* | Dims an empty room and greets whoever walks in: [Presence](presence.md) |
| *Follower screens* | A screen that moves to the wall you are near |
| *Grab & move in the room* | Pick a piece up with your hand or a controller and put it on another wall |
| *Evening wind-down* | Warm and dim in the evening, asleep when nobody moves. A wind-down switched on by hand ends at the morning end hour, fading back over its ramp duration. Quiet hours are here too |
| *Focus / Do Not Disturb* | Alerts become a small dot in the corner. Choose *For an hour*, *Until morning* (end of quiet hours), or *Until I turn it off*; timed Focus ends by itself and does not come back if it expired while lumap was closed. Safety alerts still break through |
| *Notifications* | What each app may put on the wall: [Notifications](notifications.md) |
| *Wall controls & menus* | Spatial menus on your pieces, and Wall Buttons you can press on the wall |

[What the room can do by itself](room-behaviors.md) has the steps for each. It also covers
Saved room Atmospheres, Piece audio & chimes, Interaction sound packs and Gyro pointer audio.

## Kept in the room

The scene belongs to the room as well as to the show. lumap keeps each room's scene separately on
this computer under `rooms/<id>/ambient-room.toml` in its settings folder, with your follower
screens, wind-down and grab settings. A show file can name its room with `room = "<id>"`; older
shows without a room id use the `default` room.

If you used an older lumap with a single `ambient-room.toml`, lumap copies it once into
`rooms/default/ambient-room.toml` and leaves the original file untouched as a copy. **New** and
**New show, keep the projectors** stay in the same room. Opening a show never merges another
show's pins, followers, surfaces, or ambient pieces into it, and never marks the show unsaved;
opening a show from another room switches cleanly to that room's own saved file (and says so in
the status line when that room has a scene). An older show with no room id joins the room that is
open without changing the show file.

What you change on the card while live is written into the show file a couple of seconds later, so you do
not have to stop the room to give it a clock. Shows, autosaves, the room ambient file, and manual
override updates are all written on one ordered background writer thread so saving never holds the
wall, and override updates wait until a fader settles before writing. Closing lumap waits for writes
in flight (showing **Saving...** if it takes more than half a second).

## Addresses

For a controller or another program: `/ambient/on` (1 shows the scene, 0 sends it away),
`/ambient/hold` (1 keeps it off), `/ambient/level` and `/ambient/quiet` (0 lifts the quiet hours, 1 keeps
them). All are in [OSC addresses](../reference/osc.md#ambient).

## Related

- [Presence and the manual override](presence.md)
- [Automations](automations.md)
- [Keep the room running](after-a-restart.md)
