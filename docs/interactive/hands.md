---
updated: 2026-12-22
related: [zones-and-gestures.md, ../design/room-effects.md, ../rig/camera.md]
---
# Paint and grab with your hand

Draw on the wall with a pinch, and drag corners from where you stand.

## Hands

lumap follows your hands with two small model files that learned what a hand looks like (Google
MediaPipe, Apache-2.0). The installer puts them in a `models` folder beside `lumap.exe`. They run on
this computer, and no picture leaves it. The `LUMAP_MODELS` environment variable points at another
folder. If you build lumap yourself, `installer/fetch-models.ps1` downloads them.

lumap follows two hands at most per camera. When several proven cameras see the wall, lumap fuses their hand tracks
into one shared list so covering or blocking one camera lets another keep tracking your hand. The hand it has followed
longest is the one that draws, grabs and makes signs. Somebody else's hand takes over when it is held up open and the
first has done nothing for two seconds, so a hand resting in a lap does not keep everybody else out. A hand that is
hidden for a moment, up to a third of a second, is still the same hand when it comes back. Left or right hand is
worked out from each camera's scan map rather than assuming a selfie picture, and no face or camera picture is kept.

A hand near the camera is found at once. In the last rig measurement, hands were read reliably up
to 1.5 m (8 of 8), partly at 2 m (2 of 8), and not at 2.5 m; re-measuring real room distances
requires a camera rig. Across the room, finding a hand can take most of a second: lumap looks at
one part of the picture at a time, first where something moved and where it sees a shadow.

When lumap is not sure, it does nothing and never guesses. Low-confidence readings, carried frames,
non-finite timestamps, hands resting passively or oscillating while talking, and hands reaching
without stopping open first are held back instead of firing signs. A sign guard also suppresses
signs inside or just leaving a head zone when head zones are supplied.

**Paint with your hand** (Design, the *Room FX* group of the **Library**). Open your hand, then
pinch thumb and finger to draw, and open your hand to stop. The line starts the moment they meet. Before the first line, stop with your hand open for a fifth of
a second, so that lumap can tell you from somebody who reaches for a glass. After that, draw one line
after another. If a first line does not start, pinch again. Keep a fist closed for a second to wipe the paint: a ring closes
round your hand meanwhile, and opening it stops that. Undo (`Ctrl+Z`) brings the paint back, in a live show
too (there the closing ring is on the wall only with *Show the ring in a live show* on). Its panel has *Draw at this computer*: choose
a *Drawing webcam* (a webcam on the desk, facing you) and draw in its mirrored preview. The scan
stays calibrated to the wall camera; with a separate drawing webcam its whole picture stands for
the projector's whole picture. *Clear the paint* wipes it too, and Undo brings that back as well.

**Grab corners with a pinch.** In Design, on the projector's own picture (*View* ▸ *Projector*),
turn on *Edit on the wall*; once the projector has a scan, *Hands* appears beside it. Pinch near a corner on the real wall to grab it, move, and open your
hand to let go: one undo step per grab. The corner stays as far from your hand as it was, so it does
not jump, and a pinch shorter than a quarter of a second grabs nothing. Open your hand before you pinch. It moves the corners of four-corner surfaces only.

## Try your hands

*Try your hands* is a window to practise in. Nothing in the show changes while it is open: no hand
draws, wipes, moves a corner, plays a game or starts anything, and *Camera learn* waits. If you
still make a sign as you close it, that one starts nothing either.

**Where.** In the panel of paint drawn by hand, beside *Hands* above the canvas, on the *Camera*
card (Perform, *Control* tab), and beside the sign an [automation](../ambient/automations.md) waits
for. A mark beside the first three says how it goes in a few words, while something follows hands.

**What you see.** The camera's picture, with the points and bones lumap follows on each hand. Each
hand has a number, which it keeps until it leaves the picture. A white ring marks the hand that
draws and makes signs, and shows where it points. Under its number stand the sign it makes and a line
that fills while you hold it: when the line is full, the sign counts. On the wall a second ring closes
round your hand meanwhile. The *Camera* card and the
*Drawing webcam* show the same marks. No picture is kept or sent.

**Signs.** Seven small drawings show how each sign is made: pinch, open hand, fist, swipe left, swipe
right, thumbs up and point. Each gets a tick once lumap has read it from you. When your hand has the
shape of a sign and it does not count, a line says what is missing: open your hand first (or close it first, for the open hand), close your fingers all the way, hold it
still, hold it up, or turn it to the camera. [Holding a sign](zones-and-gestures.md#zones-and-gestures)
says how long each takes.

**Switches.** *Follow hands* turns all of it off: no hand draws, moves a corner or makes a sign until
you turn it on again. In a live show, press **Hands on** / **Hands off** on the LIVE LOCK bar, or
press `H` (not while typing). Zones and Blackout still work when hands are off. No hand sign ever
starts a recording, and none can black the wall out unless *A hand sign may black the wall out* is
ticked on the Camera card. *Show the ring in a live show* is off at first: the ring
that marks your hand on the wall is there while you make the show, and gone when you go live. Turn
it on if you paint in front of people and want to see where your hand is. It is kept with the show,
and Undo takes it back. *Bring the paint back* is there after a wipe, and on the bar of a live show.
*Done* or `Escape` closes the window, and so does going live.

## Quick hands

In a dim room a webcam takes each picture slowly, and a hand that moves quickly is only a smear in
it. So while lumap follows your hand it has the webcam take shorter pictures, holds its focus, and
makes up for the lost light as far as the picture stays clear. That is the switch *Set the camera
for quick hands* in *Try your hands*. It is on at first, and kept on this computer.

- **How it goes.** Hold your hand still for a moment. The line under the switches says that the
  camera is being set, and a second or two later how short its pictures are. Then the camera is left
  alone, whatever changes on the wall. Only light that stays different for ten seconds is a reason
  to set it again.
- **What you see.** The camera's picture can get darker or grainier. The *Camera* card in Rig says
  so too while it lasts. Nothing changes on the wall, and it works the same in a live show.
- **Your own picture back.** Turn the switch off, and the camera has its own settings back at once.
  They also come back by themselves when nothing follows hands any more, a minute after the last
  hand, and when lumap closes.
- **In the dark.** When no shorter picture shows your hand well, the camera keeps its own
  settings, and the window says so. A slow hand is still followed. Turn on a light for quick ones.

lumap can do this with webcams on Windows. Phones, network cameras and action cameras choose for
themselves. [Who sets the camera](../rig/camera.md#who-sets-the-camera) says what comes before hands.

## When a hand is not seen

One line under the picture says what is most in the way. It stays for about a second, so that you
can read it, but a hand that is found shows at once.

| It says | What to do |
|---|---|
| No hand seen | Hold one hand up, open, where the camera can see it, or come closer |
| Come closer | Your palm, from the wrist to the knuckles, is too short in the picture. The line gives its length and the length it needs: a fortieth of the picture's longer side, which is 32 pixels of 1280. How near that is depends on the camera's lens |
| It is too dark | Turn on a light |
| The camera sees nothing: is the lens covered? | The picture is black and even all over, not a dim room with things in it. Take the lens cap off, or move whatever covers the camera |
| Too dark to keep up with a quick hand | Your hand is followed while it moves slowly. Turn on a light for [quick hands](#quick-hands) |
| Hands are slow: signs may come late | The camera is being read slowly for a few seconds. Close other apps that use the camera or computer, or move more slowly |
| The camera is late | It is more than 0.4 seconds behind, and the line says by how much. Everything your hand does shows that much later: move slowly, or use a webcam on a cable |
| Not in front of the picture on the wall | The scan knows only the part of the wall that the projector lights: move your hand there |
| Scan the room first | Signs work without a scan. Drawing on the wall and moving corners need one made with this camera |
| The camera has moved | Put it back where it was, or scan again |
| The camera stopped | Wake the phone, or check the cable |
| Hands cannot be followed here | The hand files are missing, or this lumap was built without hand tracking. The line names what is missing, and *Get the lumap installer* opens the page to get it. *Paint with light* works without them |

Hands are tracked in the camera's picture, so a hand that is backlit, far away or half out of the
picture may not be found.
