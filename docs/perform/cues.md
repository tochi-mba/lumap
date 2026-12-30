---
updated: 2026-12-22
related: [self-running-list.md, console.md, go-live.md]
---
# Cues and GO

Keep a look as a cue, and fade from one to the next.

A **cue** is a snapshot of what is on the walls now, with a time for the fade into it. You make a few,
put them in order, and press GO to go from one to the next.

## Before you start

- A [surface](../design/surfaces.md) with content on it.
- **Perform** open, with **Cue list** chosen at the top left. The [Storyboard](#the-storyboard) shows the
  same cues as pictures.

## Keep a look as a cue

1. Make the wall look the way you want it.
2. Type a **Cue name**, if you want one.
3. Set **Fade**: how many seconds the change takes.
4. Press **Keep this look as a new cue** (or press `C` while not typing in a box or inside an open sheet).

You should see a new card in the **Running order**. It goes in after the cue you had selected. In
[a list that runs itself](self-running-list.md) it goes where the show is.

## Change a cue

1. Click the cue's card.
2. Change **Rename** or **Cue fade**. The name that OSC uses for the cue stays the same.
3. To give it a new picture, make the wall look right. Then press the button that starts with "Save what
   is on now into" and the cue's name. Point at it first to see what would change.
4. To take it out, press **Delete cue**.

Undo (`Ctrl+Z`) brings the old one back.

Right-click a cue for more: **GO this cue**, **Quick fade**, **Duplicate this cue**, **Remix look**,
**Move up**, **Move down** and **Delete this cue**. **Big moment with this cue** makes the room effects on
the wall do their [big moment](../design/room-effects.md#big-moment-now) once the cue has faded in.

When a controller is the room lamp, a cue with its light in it has a small colour beside its name. Click
it to change that colour. On the Storyboard, a cue card that holds individual lamps also shows *Also keeps
1 lamp* or *Also keeps N lamps*.

## Put the cues in order

Drag a card by its dots, or right-click it and choose **Move up** or **Move down**.

## Run the cues

| To do this | Press | From another app |
|---|---|---|
| Keep the current look as a new cue | **Keep this look as a new cue** or `C` | (editor) |
| Fade to the next cue | **GO** or `Space` | `/cue/go` |
| Go to one cue | **GO** on its card | `/cue/<id>/go` |
| Go back one | **Back** | `/cue/back` |
| Stop where it is | **Stop all** | `/cue/stop` |
| Mute all sound until the show ends | `M` (*Sound muted until the show ends*) | (live key) |
| Mark lyrics at the current beat | `K` (*Mark lyrics*) | (live key) |
| Make the wall dark | **Blackout** or `B` | `/show/blackout 1` |

- Beside **GO**, "Next:" names the cue that comes. The one that is on carries a *live* pill.
- GO stops at the last cue. To start again, press **GO** on the first cue's card.
- **Stop all** stops a fade half way, and the music. The look stays. GO goes on with the next cue.
- In a list that runs itself, **Back** works as in a music player. More than two seconds into a part it
  goes to the start of that part. Press it again for the part before.

## Stop a doubled press

A new show sets **GO guard** to 0.3 seconds so a doubled press is ignored and the status line says
*GO ignored: pressed twice*. Older show files keep the value they were saved with. Set **GO guard**,
on the bar across the top, higher or lower as you need. It goes up to 5 seconds, and 0 turns it off.
Its address is `/show/go_guard`. **Back**, and **GO** on a cue's own card, are never held.

## The Storyboard

**Storyboard**, at the top left of **Perform**, shows the same cues as cards with a small picture of the
room. Each card is a **moment**: one part of the show.

To add one, make the room look right and press **+ Save current room as moment**. It is named "Moment 1",
"Moment 2" and so on, and fades in over 1 second. Double-click a name to change it.

Each card has pills:

- **The timing pill.** On a made show with a song it says when the moment starts and which part of the song it is
  on, such as "At 0:42 - Big", or only "At 0:42" when lumap heard no parts in the song. Otherwise it says how long
  the moment stays, or that it waits for you. Point at it for the start time to a tenth of a second. Click it to
  choose: **Until next song part**, **Stay for 10 s**, **Stay for 20 s**, a length of
  your own under **Custom seconds...**, or **Wait for my click (Next)**, which waits for GO.
- **How this one comes in:** **Snap on the beat** (no fade), **Smooth fade (1 s)**, **Slow melt (3 s)** or
  **Flash blackout** (a very short fade, 0.15 seconds).
- *Beat flashes: On* or *Beat flashes: Off*, in a show made to music: the flashes of light on the beat.

And buttons:

- **Play** goes to that moment now.
- **Remix** tries another colour and speed on just this moment. Press it again for another.
- **Copy** makes a second one, and the bin deletes it.

Drag a card by its dots to move it. With a card selected, `Up` and `Down` go to the next one and `Enter`
plays it.

With one moment or none, the card *Start your show in 3 steps* helps you begin: **Add a song**,
**Quick-make from song** and **Preview in Practice Wall**.

Click or drag along [the song strip](music.md#the-song-strip) to put the whole show at that point of the
song. An older show whose cues wait for GO opens on **Cue list** instead.

## What a cue holds

A cue keeps, for the whole show:

- each surface: whether it shows, and how strong;
- each projector: on or off, brightness, contrast and gamma;
- each film: playing or not, looping or not, and its speed;
- the room lamp's colour and brightness, when there is one;
- each controller lamp's colour, brightness, and whether it follows the room's colour (never where the lamp
  stands, or which controller it is).

A cue saved before a lamp was added leaves that lamp alone. If a lamp is removed after the cue was saved,
the cue skips it without a message. If a lamp's controller is switched off, it keeps the cue's value and
takes it when it comes back.

It does not keep **Master**, **Blackout** or the blend widths. Those stay as you set them, whichever cue
comes.

In a fade, numbers such as brightness slide from the old value to the new, and a lamp fading from one
colour of its own to another blends smoothly through red, green and blue. Things that are on or off switch
half way, and switching a lamp between its own colour and the room's colour applies the new setting
without blending.

## If it goes wrong

- **GO** is grey: see [Greyed-out buttons](console.md#greyed-out-buttons-and-the-countdown).
- GO works, but the wall stays dark: look at **Blackout** and **Master**, then at
  [Nothing on the wall](../reference/troubleshooting.md#nothing-on-the-wall).
