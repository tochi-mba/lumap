---
updated: 2026-12-22
related: [zones-and-gestures.md, ../design/room-effects.md]
---
# Paint and grab with your hand

Draw on the wall with a pinch, and drag corners from where you stand.

## Hands

lumap follows your hands with two small model files that learned what a hand looks like (Google
MediaPipe, Apache-2.0). The installer puts them in a `models` folder beside `lumap.exe`. They run on
this computer, and no picture leaves it. The `LUMAP_MODELS` environment variable points at another
folder. If you build lumap yourself, `installer/fetch-models.ps1` downloads them.

lumap follows two hands at most. The one it has followed longest is the one that draws and grabs,
until it leaves the picture: somebody else's hand does not take over. A hand that is hidden for a
moment, up to a third of a second, is still the same hand when it comes back.

**Paint with your hand** (Design, the *Room FX* group of the **Library**). Pinch thumb and finger to
draw and open your hand to stop. Keep a fist closed for a second to wipe the paint: a ring closes
round your hand meanwhile, and opening it stops that. Undo (`Ctrl+Z`) brings the paint back, in a live show
too. Its panel has *Draw at this computer*: choose
a *Drawing webcam* (a webcam on the desk, facing you) and draw in its mirrored preview. The scan
stays calibrated to the wall camera; with a separate drawing webcam its whole picture stands for
the projector's whole picture. *Clear the paint* wipes it too, and Undo brings that back as well.

**Grab corners with a pinch.** In Design, on the projector's own picture (*View* ▸ *Projector*),
turn on *Edit on the wall*; once the projector has a scan, *Hands* appears beside it. Pinch near a corner on the real wall to grab it, move, and open your
hand to let go: one undo step per grab. The corner stays as far from your hand as it was, so it does
not jump, and a pinch shorter than a fifth of a second grabs nothing. It moves the corners of four-corner surfaces only.

## Try your hand

*Try your hand* shows the camera's picture with the points lumap follows on your hand, says whether
it sees the hand and what to do when it does not, and names the sign you make. The button is in
three places: in the panel of paint drawn by hand, beside *Hands* above the canvas, and on the
*Camera* card (Perform, *Control* tab). A mark beside it says the same in a few words, while
something follows hands.

*Follow hands* in that window switches all of it off: no hand draws, moves a corner or makes a sign
until you turn it on again or start lumap anew. *Bring the paint back* is there after a wipe, and on
the bar of a live show. Going live closes the window.

**What it says, and what helps.** With no hand seen, hold one hand up, open, where the camera can
see it, or come closer. When your hand is small in the picture, come closer: how near depends on the
camera's lens. When it is too dark, turn on a light. When the camera stopped, wake the phone or
check the cable. A camera more than 0.4 seconds late still works, and everything shows that much
later: move slowly, or use a webcam on a cable.

**What can go wrong.** If the models are missing, or the build has no hand tracking, the paint
panel says *Hands cannot be followed here* and why (which model is missing from which folder),
and *Paint with light* still works. Hands are tracked in the camera's picture, so a hand the
camera cannot see clearly (backlit, far away, half out of frame) is not followed.
