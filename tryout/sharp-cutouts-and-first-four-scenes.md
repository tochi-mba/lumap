---
id: sharp-cutouts-and-first-four-scenes
title: Projector-resolution cutout masks, first four scenes, and off-loop playback
status: untested
priority: 1
area: library
gear: [projector]
session: dark-room-projector
todos: []
added: 2026-12-18
last_tested: ""
---

Takes about 20 minutes. You look at the wall from close up: keep your back to the projector
and do not look into its lens.

## Setup

- A dark room and the real projector, with a surface fitted to a real feature of the wall and
  a second surface beside it.
- A heavy film (a large file, or one on a slow USB stick) and a file that is not a film
  renamed to `broken.mp4`.
- The projector's window open.

## Steps to try

1. In **Design** select the first surface. In the inspector open the tab **Masks & Pins** and
   press *+ cut-out*. Drag its points to make a shape, and set *Feather* low. Walk up to the
   wall and look at the edge. *See:* a clean edge, with no stairs.
2. Raise *Feather*. *See:* the edge turns into a smooth fade, still with no stairs or bands.
3. In the **Library**, filter *Looks*, press in turn **Astrolabe vault**, **Kyoto rain
   window**, **Cathedral corridor** and **Kintsugi moon**. Look at each at full **Master** and
   at about half.
4. Put one of them on the second surface. On the first surface add the heavy film (drag it
   from its folder onto the surface). *See:* the scene on the second surface keeps moving
   while the film opens.
5. Change looks quickly, one after another, and drag the lumap window about meanwhile.

## What good looks like

- Cut-out edges are sharp at the projector's own resolution, and a feathered one fades evenly.
- The four scenes move smoothly, end softly instead of at a hard edge, and throw nothing where
  they are dark (no grey haze over the surface).
- A slow film never makes the other surface or the window stutter: its surface keeps its last
  picture, or stays empty, until the film is ready.

## What a fail looks like, and what to note

- Stair steps on a cut-out's edge. A grey rectangle round a scene. A frozen frame.
- Any pause on the second surface while the film opens.
- Note: a close-up photo of the edge, the scene's name, the film's size and where it is
  stored, and the newest log in `%LOCALAPPDATA%\lumap\logs` (`lumap logs why` in a terminal
  says what was slow).

## Edge cases to poke

- In **Rig** select the projector and tick **Mix in linear light**: look at where two
  soft-edged surfaces overlap.
- Drag `broken.mp4` onto a surface while a scene plays beside it: the surface stays as it was,
  lumap says what is wrong, and there is no magenta pattern.
- In the **Library**, filter *Light*, press *White* and move **Warmth** (1800 to 6500 K) and
  **Soft edge** (0 to 40 %) on a surface that also has a cut-out.

## Back to normal

- Untick **Mix in linear light** if it was off before. `Ctrl+Z` until the cut-out and the
  looks are gone. Delete `broken.mp4`.

## Where this stands

- The to-dos this sheet named when it was written (`cut-outs-sharp-as-the-projector`,
  `scenes-drawn-first-four`, `content-drawn-off-the-frame-loop`) are not in `todo/` now; the
  features are in the app.
- This sheet used to name the scenes *Rainbow*, *Sparks*, *Lava* and *Stardust*. No look has
  those names. The four drawn scenes are the ones in step 3.
