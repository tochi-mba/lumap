---
id: somebodys-in-there-reads-as-a-room-behind-the-door
title: Somebody's in there - light round a closed door reads as a room behind it
status: untested
priority: 2
area: library
gear: [projector, stereo-or-surround]
session: dark-room-projector
todos: []
added: 2026-12-21
last_tested: ""
---

Takes about 15 minutes. With music the light flares on the beat, never faster than three
times a second. Do not look into the projector's lens.

## Setup

- The real projector on a closed door (or a cupboard) in a wall, the room dark or dim.
- A surface fitted tight to the door's edges in **Design**, and some wall and floor round the
  door that the projector reaches.
- A song with a strong beat, and speakers.

## Steps to try

1. In **Design** select the door's surface. In the **Library** choose the filter *Looks* and
   press **Somebody's in there**. *See:* the door goes black and warm light leaks out round it.
   A second surface, named after the door with `-light-behind`, appears in the list.
2. Look at the door from the middle of the room and from both sides for a minute. *See:* about
   every quarter of a minute two feet cross the gap at the bottom, stop, and go on.
3. Move *How far the light spills, in % of the door's width* to 2, then to 25.
4. Play the song, then stop it. *See:* with the song the light pumps, flares on the beat and
   changes colour, and many feet shuffle; when it stops it is one warm lamp again.
5. Press `Ctrl+Z` once. *See:* the light is gone and the door shows what it showed before.

## What good looks like

- The whole door face is black: no light on its face or on its frame inside the fitted edge.
- The light is brightest at the floor and fades to nothing on the wall before it reaches
  anything a metre away.
- One undo takes all of it away.
- A guest who did not see it switched on asks who is in the cupboard.

## What a fail looks like, and what to note

- Light on the door's own face. A hard-edged lit rectangle round the door.
- Light on a side the projector cannot reach, with no reason given.
- Two undos needed, or the door left black after undo.
- Note: a photo from the middle of the room and from each side, the settings, the status line,
  and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A door seen at a slant from the projector: the light still hugs all four edges.
- A light switch or a shelf right beside the door: turn that side off under **Sides of the
  light** in the door's panel, and check the rest still reads as a room.
- A beam that ends above the floor, or a sofa in front of the door's bottom: the floor gap is
  off by itself with the reason beside it, and somebody passing still shows as a soft shadow
  along the top and down a side.
- Move the door's corners and put the look on again: the light follows the door.
- **Blackout** (`B`) while music plays: the wall is black at once.

## Back to normal

- `Ctrl+Z`, or put another look on the door. Stop the song.

## Where this stands

- The to-do this sheet named when it was written, `look-somebodys-in-there`, is not in `todo/`
  now; the feature is in the app.
