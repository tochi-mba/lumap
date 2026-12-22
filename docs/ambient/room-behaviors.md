---
updated: 2026-12-22
related: [room-switch.md, presence.md, notifications.md, day-parts.md]
---
# What the room can do by itself

Turn on follower screens, moving pieces by hand, the evening wind-down and the rest, one at a time.

**Before you start:** you need an [ambient scene](room-switch.md) with something in it. Every card here
is in the **Ambient** workspace, under **Room behaviors**, unless it says otherwise.

## Dim the room in the evening

**Evening wind-down** makes every wall warm and less bright, and can put the room to sleep.

1. Turn on *Evening wind-down* to have it now.
2. Set *Warm amber* and *Max brightness ceiling* to what your eyes like.
3. For every evening, open *Wind-down schedule*, tick *Follow evening schedule*, and set *Start hour* (21 at
   first) and *End hour* (7 at first). *Ramp time* is how slowly it comes and goes.
4. To have the wall go dark when nobody moves, set *Sleep after stillness* to a number of minutes. At 0
   it never sleeps, and it sleeps only while the wind-down is on. *Soft floor sliver when asleep* leaves a little light near the floor.

You should see the pill on the card say that the wind-down is active, or scheduled.

The room settles into sleep over 15 seconds. Movement, a touch or *Wake room* wakes it in about two
seconds. A start of lumap wakes it too. While a show has the wall, the wind-down waits:
see [When a show has the wall](last-light.md#when-a-show-has-the-wall).

## Keep alerts out of the way

**Focus / Do Not Disturb** is for work, a film or a guest asleep on the sofa. Turn it on, then choose
what it does:

- *Freeze follower screens* keeps them where they are.
- *Mute companion voice* and *Mute piece chimes* keep it quiet.
- *Soften wall alerts* turns a notification into a small dot in the corner, the *Calm corner alert*. **Clear** takes the dot away.

Only alerts from *Safety alert sources* still come through as they are. See
[Safety alerts](notifications.md#safety-alerts-and-private-notifications).

## A screen that follows you

**Follower screens** are pictures with a job, such as your main screen or the companion, that fade across to
the wall you are near.

1. Press *Add Follower*.
2. Turn on *Wake on camera motion* too, with a camera that sees you. That is how lumap knows where you are.
3. Walk to another wall.
4. To keep it where it is, press *Pin here*. The pill then reads **Pinned here** instead of **Following**. Perform has the same
   *Following / Pinned here* switch.

*Follower fine tuning* sets how fast it changes walls, and has ready-made places
for *Desk*, *Kitchen* and *Bed*.

## Move a piece with your hand

**Grab & move in the room** lets you carry a piece to another wall.

- **Hand:** pinch your fingers in front of the camera and hold for a moment, move, let go.
- **Controller you point with:** point at a piece, hold the trigger, move, let go.
- **Controller buttons:** `L1` and `R1` choose a piece, the left stick or the D-pad moves it to another
  wall, Cross (A on Xbox) puts it down, and Circle (B) cancels.

It waits while a show or a wall game runs.

## Menus and buttons on the wall

**Wall controls & menus** puts Spatial menus on your pieces and walls, opened with a stick, a
controller you point with, or a hand held still. It also lets you place Wall Buttons: a light switch by
the door, or one beside the bed that starts the wind-down.

## Save the room as it is

**Saved room Atmospheres**, further up in the left panel, keeps a whole layout under a name.

1. Set the room up the way you like it.
2. Type a name, such as *Movie night* or *Work mode*, in *Atmosphere name*.
3. Press *Save room as Atmosphere*.

Press its name to bring it back.

## Clocks that tick and chime

**Piece audio & chimes** gives a clock a tick, a sound on the minute and bells on the hour.

1. Pick the clock in the room picture under **Your room**.
2. Open **Piece audio & chimes** under it.
3. Choose a ready-made set, or set *Tick style*, *Chime interval* and *Bell style* yourself. The test
   buttons beside them play each one.

*Quiet hours active window* keeps the bells to the hours you choose, and
*Mute in Focus / Do Not Disturb* silences them while Focus is on.

## Sounds for grabbing and pointing

**Spatial sound & gyro pointer audio**, in the left panel, has the small sounds you hear while you move
things. Interaction sound packs are ready-made sets for picking up, dropping and opening a menu.
**Gyro pointer audio** plays a soft sound that follows where your controller points. *Test grab sound* and
*Play test sweep (L -> R)* let you hear them first.

With two speakers a sound comes from the left or the right. With surround speakers it comes from around the
room. With one speaker you hear it all from there.

## If it goes wrong

- **A card opens but nothing happens:** look for a line on the card that says what is missing, such as a
  mapped wall or a camera.
- **Your hand is not seen:** see [Hands](../interactive/hands.md).
- **A controller does nothing:** see [Controllers](../rig/controllers.md).

## Related

- [The ambient scene](room-switch.md)
- [Presence and the manual override](presence.md)
- [Ambient sound](sound.md)
