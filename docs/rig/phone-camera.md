---
updated: 2026-12-29
related: [camera.md, scan.md]
---
# A phone as the camera

Use your phone as the camera that sees the wall, and get its picture back when it stops.

**Before you start:** a phone, a cable if you have one (steadier and less late than Wi-Fi), and somewhere to stand
the phone so that it sees the whole wall.

## Connect the phone

1. In Rig, on the Camera card, open **Use my phone**.
2. Choose **Android** or **iPhone**, and do what it says for your computer.
3. When it finds a new camera, press **Use this phone camera**. If nothing comes up, press
   **Check for phone camera**.
4. Press **Look through it** and aim the phone, so that every projector's picture is inside the frame. You can also press **Aim it** (or run **Aim the camera** in `Ctrl+K`) to turn the wall into an aiming screen with steady dots, empty rings, an arrow, and short words until it says **Got it**. Any `Full` or `Room` phone remote page mirrors those marks while aiming runs. While you carry
   the phone in, the projector shows a still black-and-white grid of square tags with no timing, so a late or stuttering
   phone still helps lumap learn the room.
5. In the phone's own settings, set its screen to stay on.
6. Press **Scan the room**.

**You should see:** the wall on the Camera card. The first picture can take half a minute.

| Your phone | What to use |
| --- | --- |
| Android, with Windows 11 | Link the phone in the Windows settings, under Mobile devices, and let it be a connected camera |
| Android 14 or newer, on a cable | Tap the USB notification on the phone and choose Webcam. Not every phone has it |
| iPhone, with a Mac | Lock the iPhone and put it near the Mac with its rear camera facing the wall |
| iPhone, with Windows | A webcam app on the phone and its partner on the computer |

**Warning:** most phones lock themselves after a minute or two, and a locked phone sends no picture. Keep it
unlocked, with its camera open, for as long as you scan or run a show with its picture.

## When its picture stops

| What you see | What to do |
| --- | --- |
| "paused" on the card, or a padlock in the picture | Unlock the phone. The picture comes back by itself, within a minute or so |
| "black" | Unlock the phone. Check that nothing covers the lens |
| "no answer" or "no new pictures" | Check that the phone is awake and on the same Wi-Fi |
| A crossed-out phone | The phone is too hot, or another app took its camera. Let it cool, close the app, open its camera again |
| A spinner | The phone is still connecting. Wait half a minute |
| The scan sheet says that the camera runs behind | Nothing. The scan takes longer, not worse |

lumap keeps trying by itself, so you never have to restart lumap. For the other words see
[What the camera card says](camera.md#what-the-camera-card-says).

**If it goes wrong:**

- [A phone camera stops, freezes or shows black](../reference/troubleshooting.md#a-phone-camera-stops-freezes-or-shows-black)
- The scan is very slow: close what keeps the computer busy, let the phone cool down, and use a cable. With a hot
  phone on a busy computer one projector can take ten minutes and more.
- The picture is on its side or upright: if lumap says "The camera's picture is upright. Turn the phone on its side.",
  rotate the phone sideways before scanning so black bars do not hide part of the wall. See
  [A camera on its side](camera.md#a-camera-on-its-side).

<details>
<summary>How it works</summary>

A phone's picture arrives late, and over Wi-Fi not equally late each time. On a busy computer it
can freeze for seconds and then run several seconds behind, sometimes twenty and more. The scan watches the
projector's light in the camera's picture and photographs each pattern once it sees the camera show it, however late
that is. Only stripes finer than the camera can resolve are timed instead, by the delay it has measured.

The scan starts each projector black, then white, and takes its white photo only once the
camera shows the light coming on. It waits up to 30 seconds, and the scan sheet says it is waiting. A camera that
froze through that black never sees the white arrive: the scan then holds black until the camera shows the light go
out, and starts again from there. So only a camera that shows neither is told that it cannot see the projector. Black
is then given twice the delay white needed, and never less than ten seconds.

A phone keeps adjusting its exposure for a few seconds after the white pattern. That is not taken for
black arriving: black is photographed once the projector's light has gone out. A stripe photo taken before a late
picture arrived shows up as a pair with no contrast, and that pair is photographed again.

When a phone stops during a scan it sends a paused screen, or a padlock. The scan waits for the room to come back,
half a minute at most, and carries on by itself. A scan started then waits the same way before it lights anything.

A phone that stops outside a scan goes on sending something that is not the room, for as long as lumap keeps the
stream open. lumap notices plain black after eight seconds, says so on the card, and opens the camera afresh, which
often brings the room back. A sign (a spinner, a padlock, a crossed-out phone) is left up for half a minute first: a
spinner means that the phone is still connecting, and opening it afresh would only make it start again. lumap goes on
trying after 16, 32 and then every 60 seconds.

A phone that drops off the network is tried again every few seconds, without slowing the editor or the
projectors, and its picture is back within about eight seconds of unlocking it. One on poor Wi-Fi that opens and
drops straight away is opened again at once the first time, then after 2, 4 and at most every 8 seconds. Once it has
sent pictures for thirty seconds, the next drop is opened again at once.

Other things in view (a television, a window, someone walking past) are ignored once the projection is found:
only the part of the picture the projector lights is watched.

</details>
