---
updated: 2026-12-29
related: [phone-camera.md, camera-check.md, scan.md, several-cameras.md, ../interactive/hands.md]
---
# The camera

Choose a camera that sees the whole wall, aim it, and turn its picture the right way up.

With a camera lumap can scan the room, find surfaces and react to people.

**Before you start:**

- A webcam or [a phone](phone-camera.md). A laptop's own camera works when the laptop sits by the projector. A USB
  webcam on a tripod sees more of the room's shape.
- On Windows, let desktop apps use the camera: Settings, then Privacy, then Camera.

## Choose and aim a camera

1. In Rig, find the **Camera** card on the left, under the projectors.
2. Choose the camera in the picker. If yours is not in the list, plug it in and press **Refresh**.
3. Press **Look through it**.
4. Press **Aim it**. The wall turns into an aiming screen: a steady dot marks each square the camera sees, an empty
   ring marks one it does not, and an arrow with a few words guides the turn until the border lights up and says
   **Got it**. It ends 3 seconds after **Got it**, after 3 minutes, when a show starts, or on `Esc` or
   **Stop aiming**. **Aiming tick sound** plays a soft tick each time the answer changes, and a connected
   controller buzzes once on **Got it**.
5. If the picture is on its side, press **Rotate left** or **Rotate right**.
6. Press **Check now** to see whether the camera sees the projectors' light.

**You should see:** every projector's picture inside the camera's picture, and "Sees all of it" on the card. Now
[scan the room](scan.md).

**If it goes wrong:**

- The card says something else: look it up in the table below.
- [Starting the camera never ends](../reference/troubleshooting.md#starting-the-camera-never-ends)
- The camera sees only part of the light, or none: see [Check that a camera sees the wall](camera-check.md).
- There is no camera at all: you can still [set the corners by hand](../design/corner-pin.md).

## What the camera card says

The word beside the camera says how it is. For a camera in trouble a box says the same in a sentence, with
**Retry camera** when trying again can help.

| It says | What it means | What to do |
| --- | --- | --- |
| "on" | It sends pictures | Nothing |
| "idle" | Nothing is using it now | Nothing |
| "starting" | It waits for the first picture. A phone can take half a minute | Wait |
| "lent" | You gave it to another app | Untick **Camera busy** to take it back |
| "copying a film" | lumap copies a film off an action camera's card, and there is no picture meanwhile | Wait |
| "frozen" | It repeats one picture. lumap starts it again by itself | If that does not help, unplug it and plug it in, or restart the phone's camera app |
| "no new pictures" | It has stopped sending pictures. lumap starts it again by itself | For a phone, check that it is awake and on the same Wi-Fi |
| "black" | It sends only black | Unlock the phone, or see what covers the lens |
| "paused" | The phone is locked, or its camera is paused | Unlock it. Check that it is not too hot and that no other app took its camera |
| "used by another app" | Another app has it | Close Zoom, OBS, Teams or whichever app it is |
| "not allowed" | The computer, or your own answer, keeps lumap from using it | Allow desktop apps to use the camera, or press **Allow** for a camera at an address |
| "will not start" | It is connected but does not start | Unlock the phone, and close any other app that uses the camera |
| "not connected" | It is not there | Plug it in, or link the phone again |
| "no answer" | A phone or Wi-Fi camera did not answer | Check that it is on and on the same Wi-Fi as this computer |
| "stopped" | It stopped. lumap starts it again as soon as it answers | For a phone, check that it is unlocked |
| "needs its password" | It wants a name and a password, or did not take the ones it got | Type them on [the camera's row](action-camera.md#the-password-of-a-network-camera) |
| "Waiting for you" | Nobody here has allowed lumap to call its address | [Say yes or no](#a-camera-at-an-address-waits-for-your-yes) |
| "needs restarting", "out of reach" | An [action camera](action-camera.md#what-this-camera-is-like) has given its one picture, or its Wi-Fi is off | Do what the line under it says |
| "problem" | Something else | Read the line under it |

Before there is a picture, its place says "Starting the camera". While the computer lists its cameras, the card says
"Looking for cameras". With none it says "No camera found": plug one in and press **Look for cameras again**. When a
camera stops, its last picture stays, dimmed, with its age over it, such as
*Last picture, 2 min ago*.

## A camera on its side

A phone that stands upright sends the room on its side, often between black bars.

1. On the Camera card, press **Rotate left** or **Rotate right**. Each press turns the picture a quarter.
2. If left and right are swapped, tick **Mirror**.

**You should see:** the room upright, here and everywhere else in lumap. The card says how the picture is set, such as
*turned 90 degrees, black bars cut*. Once a projector is scanned, lumap knows which way is up. When the picture is
not, the card offers **Rotate to match the projector**.

Turning the picture here never costs a scan: every scan turns along, and your surfaces stay where they are. Turning
the camera itself by hand is another matter: see
[When a scan no longer fits](scan-details.md#when-a-scan-no-longer-fits).

<details>
<summary>How it works</summary>

Each turn also finds the black bars and cuts them off. When the picture is too dark to tell, the bars stay as they
were. The turn is kept in the show (`[camera.view]`: `turn`, `mirror`, `crop`) and applied the moment camera pictures
come into lumap, so the card, the room view, scans, checks, lab photos and recordings all see the room upright.

</details>

## Keep it open, or lend it

A camera that closes between jobs can be slow to start again, above all a phone. Open **More for this camera** on the
Camera card:

- **Keep the camera open** holds it open between scans and photos, for up to 30 minutes. The card and a note in the
  corner say how long is left. **Let it go** ends it sooner.
- **Camera busy** gives the camera to another app while the projectors carry on. Untick it, or press **Release** on the
  note in the corner, to take it back.
- A camera row shows a **Night vision** badge when lumap detects monochrome infrared night-vision frames, so colour sampling, visible scans, and dark-room notices adjust automatically.

## Who sets the camera

A webcam on Windows chooses its focus and exposure by itself. lumap sets them for two jobs, and puts the webcam's own
settings back after each:

| Job | Why | To turn it off |
| --- | --- | --- |
| **A scan** ([Scan the room](scan.md)) | All its photos must match | **Let lumap set the camera for a scan** in Settings |
| [Quick hands](../interactive/hands.md#quick-hands) | A quick hand is a smear in a long picture | **Set the camera for quick hands** in **Try your hands** |

<details>
<summary>How it works</summary>

One camera is set at a time. A scan or a check comes first: hands give the camera back as it starts, and have it set
again afterwards. Hands also leave the camera as it is while the show is filmed, while its picture is content on the
wall, while **Borrow a Colour** looks through it, and while it keeps the projector's light out of people's eyes. With a
**Drawing webcam**, that is the one set for hands.

If the camera is unplugged meanwhile, or lumap ends without warning, its own settings are kept on this computer. lumap
puts them back when it next starts or next sets that camera. A setting you change in the camera's own app meanwhile
stays as you set it.

Lamps flicker with the mains, and very short pictures can show that as bands. lumap looks for them, and takes slightly
longer pictures when it finds them.

</details>

## More cameras

A second camera sees what the first one cannot, and joins every scan. Press **+ Add camera** and see
[Several cameras](several-cameras.md).

When several cameras have been checked, the card says which one sees the projector's light largest. If that is not the
one in use, **Use that one** makes it the show's camera. Undo takes it back.

## A camera that runs late

A phone often shows the room a second or more after it happened. lumap judges each picture against what the projector
showed when that picture was taken, so a moving show does not read as somebody's shadow, even with a camera 1.5
seconds late.

## While the camera films

Press **Test shot** on the Recording card in Perform to find what suits your camera. See
[Record the show](../perform/recording.md).

<details>
<summary>How it works</summary>

A film of the show can hold a webcam's exposure and gain, so that the wall keeps its colours, and can use a bigger
picture than everything else does. What suits a camera is kept on this computer, by the camera's name. The camera has
its own settings back whenever it does not film, also after a crash, when lumap next starts. While a scan runs, the
scan's settings come first.

</details>

## When the camera is on

The camera runs only while something uses it: its picture where you can see it, a scan, room content, or a zone or
gesture that drives something. While it does, the top bar says "Camera on", or how many are on, in every workspace and
over a live show.

1. Click it to see what the camera is used for, whether a film or scan photo is kept, and what may be sent on.
2. Press **Turn the camera off** to make everything let go of every camera. A camera's picture on the wall goes black,
   a film under way ends, every live camera preview (including the companion's camera preview and published
   `/api/companion/view.png`) is cleared immediately, any active 30-second companion camera-view ask window ends so
   turning the camera back on does not resume sending old frames, and **The camera is off** is shown with
   **Turn the camera on**. This choice is saved in your computer's settings, stays off after a restart, fails closed if
   the settings file or `camera_off` cannot be read, and appears on the **Before you go live** check.
3. Press **Turn the camera on** when you want them back.

**Show a small dot on the wall while it is on** puts a dot in the corner of every projector, for guests.

<details>
<summary>How it works</summary>

A camera that was still starting when you turned it off is closed the moment it answers, and nothing sees its picture,
even after you turn the cameras on again. While the cameras are off, looking for a Wi-Fi camera tries nothing and says
that the cameras are turned off, a search under way stops asking the camera anything, and a picture that a search,
**Re-test stream**, or the companion's preview showed is taken off the screen and removed from memory.

An action camera keeps sending, because it would not start again, but nothing looks at its picture, and a picture it
sent before is not kept.

</details>

## Where the pictures go

Camera pictures, scans and recordings stay on this computer: scans in `<show>.scan/`, films in `recordings` beside the
show file. While a scan runs or has a kept room photo (`camera.png`), the camera mark says so instead of saying
"Nothing is recorded": **"The scan keeps one photo of your room, in this show's folder. Nothing leaves this
computer."** When **Do not keep photos** is on during a scan, it says **"Do not keep photos is on, so this scan keeps no
room photo. Nothing leaves this computer."** From there you can press **Show the photo**, toggle **Do not keep photos**
(which stops future scans from writing `camera.png`, though Wall Sim cannot show your room and edges cannot be found
again without it), or press **Delete kept photos** with a one-step confirmation. Screen readers hear the scan start and
end once. Three things can send a picture further, and each is off until you turn it on:

- **The Co-Pilot** sends a room photo to Claude only with **Allow sending room photos to Claude** ticked. A step that
  needs a photo asks first, with **Allow photos & approve**.
- **The AI Companion** sees the simulated wall, not the camera, unless **Allow AI to access live camera** is ticked or
  the **Open room** privacy tier is chosen. Then a program that asks the phone remote for the companion's view gets
  the camera's picture only for 30 seconds after a person asks that program something: by voice, in lumap or on a
  paired phone. A program that only asks for the picture gets none, and nor does a guest's phone open it. What lumap
  does by itself (*Quiet for an hour*, *dimmer*) goes to no program, so it opens nothing. Unticking it, turning the
  companion off, or opening another show takes that picture down at once. See
  [the AI Companion](../developers/companion.md).
- **The lab.** `lumap --lab` serves camera photos to programs on this computer only. See
  [the lab](../developers/lab.md).

<details>
<summary>How it works</summary>

With the companion's view on the live camera and the phone remote on, a program that asks the remote for the
companion's view (`/api/companion/view.png`) gets the camera's picture (up to twice a second) only during the 30-second
window opened when a person asks that program something: by voice, in lumap, or on a paired phone. A program that only
asks for the picture gets none, and neither a guest's phone nor lumap's own automatic actions open that window. Turning
the camera off, unticking the permission (or the permission going off any other way), turning the companion off, or
opening another show takes that picture down at once. The remote then answers with no picture (canonical refusal reason:
*"no one has asked in the last 30 s"* when outside an ask window) until a new one is
allowed.

</details>

### Agreed to on this computer, for this show

The companion's camera view, **Listen through microphone** and a widget's **Allow internet fetch (opt-in)** are agreed
to on a computer, for one show. A show file someone sent you can say yes to them, but on your computer they stay off
until you tick them yourself. Opening the show says which are off and where to turn them on.

- Only your own tick turns one on. Undo, a rule, the lab or an assistant can turn one off but never on.
- **Save As** takes your ticks along. The same show on another computer, or copied under another name outside lumap,
  starts with them off.
- If the status line says that a permission is not kept yet, tick it again in a moment, or wait: lumap tries again by
  itself.

The addresses a show's rules may call are agreed to in the same way: see
[Automations](../ambient/automations.md#what-a-show-may-call-from-your-computer).

<details>
<summary>How it works</summary>

The companion's camera view, **Listen through microphone** and a widget's **Allow internet fetch (opt-in)** are agreed
to on a computer, for one show. A show file someone sent you can say yes to them, but on your computer they stay off
until you tick them there: opening the show says which are off and where to turn them on. What you tick is kept in
`consents.toml` in the settings folder, by the show file's full path, so the same show opened on another computer, or
copied to another name outside lumap, starts with them off (*Save As* takes them along). Unticking takes the consent
back. A show never saved keeps what you ticked until it is closed or saved. The shows in your recent list when you
first ran this version keep what they had, once, and only once: `consents.migrated` beside it remembers that this was
done, so a `consents.toml` that is lost does not do it again, and one that cannot be read is kept as
`consents.bad.toml` (then `consents.bad.2.toml`) and counts as nothing ticked. The status line says so once, naming
the copy: camera, microphone and internet permissions are then off for every show until you tick them again. A
`consents.toml` that is there but cannot be read just now (another program holds it) is left as it is: a show opened
meanwhile starts with them off, and what you change is kept once it can be read again.

Two lumaps open at once (or two windows on the same show, or the editor and a `lumap` command)
each keep only the switches they changed: before writing, each reads the book again while
holding `consents.lock` beside it and puts on it only what you turned off or on in that
window, switch by switch, so neither undoes the other's. If one window unticks the camera and
another, which still has it on, ticks the microphone, the book ends with the camera off and
the microphone on, and the other window turns its camera off too within a few seconds and says
so: the book always wins toward off, and the next open follows the book.

Only your own tick turns one of these on. **Undo** and **Redo**, a rule's step taken back, a
rule's **Try it** putting the show back after ten seconds, a widget copied or brought back, the
lab or an assistant can turn a permission off but never on: whatever else turns one on is put
back off at once, nothing is kept for it, and the status line says once that only your own tick
turns it on. So undoing an untick leaves the switch off: tick it again to turn it on. The same
holds before anything draws or fetches: a widget's internet fetch put on the wall by recalling
a saved Atmosphere, or any other way but its own box, is off before the widget is first asked
for its picture. Opening a show also clears every yes inside the copies it keeps of sources
(saved Atmospheres, held rules) that this computer has not agreed to, so a show someone sent
cannot carry one in. A show never saved keeps what you tick there; when it is first saved,
only what you ticked yourself is kept, and anything else that was on is turned off and said.

An untick that cannot be kept at once (another lumap holds the lock for more than two seconds,
or the book cannot be written or read) is never dropped: the status line says once that it is
not kept yet, lumap tries again every three seconds without holding up the picture, and the
status line says when it is kept, in place of what it said before. Closing the window or
leaving show mode tries once more for the full two seconds; if the book is still held, the
untick is left in a small file beside it (`consents.pending-off.<number>.toml`, naming the
show's file and when), the status line and the log say so, and the next lumap that writes the
book or opens a show puts it in the book first, once the show's file can be found. Such a file
only ever turns a switch off, and never one you ticked again after it. While such a file
cannot be read, every permission of every show stays off and the status line names the file:
remove it to have the book's ticks back. A tick that cannot be kept at once
does not wait: it is put back off and the status line asks you to tick it again in a moment, so
a late tick can never land after an untick made since in another window. While the show's file
cannot be found (a network share or a USB stick gone for a moment), lumap decides nothing
about its switches: what is on stays on, and an untick waits until the file is back.

Saving never takes a yes out of the show's file just because this computer has not agreed to
it: the file keeps saying what it said when you opened it, so the person who made the show
still has it on at home. Only a switch you change here is saved as you set it.

The addresses a show's rules may call are kept in `this-computer.toml` beside `consents.toml`.

</details>

### A camera at an address waits for your yes

A network camera, a Wi-Fi camera and an action camera are each an address, and a show file someone sent you could name
any address in your home. So lumap calls none of them before somebody at this computer has said yes.

1. Open the show. The window **This show asks for your say** has a box for each camera, with its whole address.
2. Tick the cameras that are yours.
3. Press **Save my choices**.

**You should see:** the camera's picture. A yes counts for every show on this computer. Typing an address yourself, or
adding a camera lumap found on your network, counts as a yes too.

Until you answer, the camera says "Waiting for you", with **Answer now**. Everything else in the show plays. To change
an answer, open **Smart Home & Webhooks** in Controllers: **What this show may call** lists each camera, with **Allow**
and **Stop allowing**. A webcam plugged into this computer has no address, so lumap never asks about it.

<details>
<summary>How it works</summary>

- Opening such a show asks once, in the window **This show asks for your say**, with a box for
  each camera and its whole address. The address that wakes a camera is named there too. Tick the
  ones that are yours and press **Save my choices**.
- A yes counts for every show on this computer, and lumap does not ask about that camera
  again. It opens by itself from then on, in a room that starts with the computer too. Typing an
  address yourself, or adding a camera lumap found on your network, counts as a yes.
- Your own shows from before this version are asked about once, because lumap cannot tell who
  made them. Before you leave a room to start by itself, open its show once and answer.
- Until you answer, the camera says **Waiting for you**, with **Answer now**. Its content on the
  wall says so too, on a card that names neither the camera nor its address. Nothing is sent to
  the camera, and everything else in the show plays. If you say no, the content is dark and the
  camera says **Not allowed**, with **Allow** beside it.
- **Stop allowing** ends the picture at once. For an action camera that ends the connection as well, so to
  have its picture back you allow it again and restart the camera.
- During a show lumap never asks. The question comes when the show is over. A room that starts by
  itself leaves a notice on the editor's screen that names the camera.
- The address is compared whole. If the port, the path or what follows a `?` changes, lumap
  asks again. A camera's answer that sends lumap on to another address is not followed, except by
  an RTSP camera, or with your own ffmpeg if it is too old to be told not to. A camera that says
  where its picture is when it is woken is not taken at its word either: if that is another port or
  path, lumap asks you about it first.
- A playlist address, such as one ending in `.m3u8`, is not opened, because a playlist can send
  lumap to any address. The camera then says so. Give it the camera's `rtsp://` address instead, or
  the address of its MJPEG picture.
- Only a person at the computer can answer. The lab's clicks there are refused, and so are a phone's
  while it moves this computer's pointer.
- If lumap cannot write your answer to the settings folder, it counts until you close the show. lumap
  says so, and asks again next time. If the file of answers is found damaged, lumap says that too and
  asks about every camera again.
- The answers are kept on this computer and never in the show, so a show you send on takes no
  yes with it. `lumap render` goes by the same answers: a camera you have not allowed is not
  opened, and the command says so.

</details>

## Depth sensors (Kinect)

Any standard webcam works on Windows, macOS and Linux with nothing extra to install. For pitch-black rooms, beam dimming,
and 3D body tracking, lumap supports plug-and-play Kinect depth sensors on Windows through the bundled helper
(`lumap-kinect-bridge.exe` beside `lumap.exe`):

- **Kinect v1 (Xbox 360 / Microsoft 1414):** needs its 12V power adapter and the full **Kinect for Windows SDK v1.8** (not the Runtime-only installer, which rejects Xbox 360 sensors with `DeviceNotSupported`).
  Includes control for the **tilt motor**.
- **Kinect v2 (Xbox One):** needs a USB 3.0 controller/adapter and the **Kinect for Windows SDK v2.0**.

lumap detects a connected Kinect and starts the helper automatically. If something is missing, the **Camera** card shows
direct guidance for missing drivers, 12V power, or restarting the sensor, along with a **Check again** button. If the
helper stops or refuses to start, lumap keeps the helper's last error line, retries up to five times with four growing
waits between tries (2, 4, 8, and 16 seconds), and then stops until you press **Check again**, naming unknown sensors
(*This depth sensor is not one lumap knows.*) and version mismatches directly.

Once connected, the sensor also appears in the camera list as `Kinect v1 Camera` or `Kinect v2 Camera` so you can
look through its RGB camera and scan the room. On the **Camera** card, choose **Use as room camera** or toggle
**Show depth view** to see the live depth preview. The sensor feeds:

- **Wall distance** calibration for detecting hand touches near mapped surfaces (`/lumap/stage/touch/<id>`), with
  **Set wall here** beside the slider to snap to the live centre depth.
- **Dark-room presence and beam dimming** in total darkness without room lights.
- **Tilt** and **Level** controls on the Camera card when a Kinect v1 sensor is attached.
- **Game Mode OSC** for skeleton joints (`/lumap/stage/body/<id>/joint/<idx>`), viewer eye position and head aim
  (`/lumap/stage/viewer/0`), depth hands (`/lumap/stage/hand/<6..11>`), and wall-plane touches
  (`/lumap/stage/touch/<id>`).

## Use my phone

On the Camera card, open **Use my phone** and choose **Android** or **iPhone**. lumap shows the steps for your computer,
watches for the phone, and offers **Use this phone camera** when it arrives. The whole way is in
[A phone as the camera](phone-camera.md). When searching for network cameras, **Find cameras** searches all local Wi-Fi
and Ethernet adapters, not only the default route.
