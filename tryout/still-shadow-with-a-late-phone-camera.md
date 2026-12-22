---
id: still-shadow-with-a-late-phone-camera
title: Shadow effects with a late phone camera, and a backlight pool that is black at the edges
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: [room-caught-shadow-hold-still-ring, room-keep-your-shadow]
added: 2026-12-20
last_tested: ""
---

Takes about 15 minutes. You stand in the projector's light with your back to it: do not turn
round to look into the lens.

## Setup

- A dark room, the projector on a plain wall, and the phone as the camera on a stand (one that
  runs about a second late is the case that matters).
- A scan of that wall (**Rig**, **Scan the room**), and a moving show on the same projector: a
  film or a busy look on one large surface.
- The projector's window open.

## Steps to try

1. In **Design**, tab **Library**, choose the filter *Room FX* and press **Shadow fill**.
   *See:* a soft pool of light in the middle of the wall over the moving show.
2. Walk out of the light and watch the wall for a minute with nobody in it.
3. Stand still in the middle of the light for a few seconds, then walk across it. *See:* a
   rim of colour round the lower part of your shadow while you stand, none in the shadow or at the
   height of your head, and colour in the place you leave when you walk.
4. In the Library press **Shadow monsters** and do steps 2 and 3 again. *See:* two eyes and a row
   of teeth beside your shadow, lower than your chin, while you stand still.
5. With somebody else watching you from the side: stand still, then walk to and fro, crouch, lift
   both arms, and let a second, shorter person walk past. They look at your faces, not the wall.

## What good looks like

- With nobody there, nothing lights up as if it were a shadow while the show moves.
- The backlight is a soft pool in the middle of the wall that fades to black well before every
  edge of the picture: no lit rectangle shows round the frame.
- The colour stays beside the shadow. No colour, eyes or teeth land on anybody's face, whatever
  they do and however late the phone runs.

## What a fail looks like, and what to note

- Any colour on a face, or in the shadow of somebody who stands still. Note what they did.
- Patches that light up with nobody there, in time with the film.
- A lit rectangle at the picture's edge.
- A shadow left behind on the wall after you have gone.
- Note: a short film of the wall from the side, how late the phone runs (the *Camera* card in
  Rig says), the status line, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Stand near an edge of the picture: the pool is dark there, so a shadow there is faint or gone.
- Lift the room light a little: the pool still reads as a pool and not as a rectangle.
- Let the phone freeze for a moment (cover its lens, then uncover): no stray shadow is left.
- Lock the phone: the *Camera* card should say why there is no picture, and the effect should
  wait, not flicker.

## Back to normal

- `Ctrl+Z` until the effect is gone, or right-click its tile and take it off. Unlock the phone.

## Where this stands

- The to-do this sheet named when it was written, `catch-a-still-shadow`, is not in `todo/`
  now; the feature is in the app. `caught_shadow` in the code has no
  caller yet; `room-caught-shadow-hold-still-ring` and `room-keep-your-shadow` build on it: if
  step 3 fails, say so on the first of them.
