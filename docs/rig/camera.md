---
updated: 2026-12-22
related: [phone-camera.md, scan.md, several-cameras.md, ../interactive/hands.md]
---
# The camera

Choose a camera, turn its picture the right way up, and know where its pictures go.

A webcam that sees the whole wall lets lumap scan the room, find surfaces and react to people.
A laptop's own camera sitting on the projector works; a USB webcam on a tripod sees more of the
room's shape. On Windows, allow desktop apps to use the camera (Settings ▸ Privacy ▸ Camera).
The camera only runs while something uses it: its picture where you can see it, a scan, room
content, or a zone or gesture that drives something. It starts in the background, so a phone
that takes seconds to answer does not hold up the editor or the projectors; until its picture
arrives the place for it says *Starting the camera*. The cameras are looked for in the
background too: a camera card says *Looking for cameras* until the list arrives, and *Refresh*
keeps the list it has until the new one is in. Pictures stay on the computer, except a photo
you allow the Co-Pilot to send to Claude and, with *Allow AI to access live camera* on, the
companion's view (see [Where the pictures go](#where-the-pictures-go)).

## Does it see the wall?

Each camera's card says whether it sees the projectors' light, and **Check now** finds out. A scan
checks by itself first. See [Check that a camera sees the wall](camera-check.md).

## Keep it open, or lend it

A camera that closes between jobs can be slow to start again, above all a phone. Two boxes under
*More for this camera* on the **Camera** card change that:

- *Keep the camera open* holds it open between scans and photos, for up to 30 minutes. The card and
  a note in the corner say how long is left. *Let it go* ends it sooner.
- *Camera busy* gives the camera to another app while the projectors carry on. Untick it, or press
  *Release* on the note in the corner, to take it back.

Right-click the card for the same two, there called *Hold it open* and *Mark it busy for another
app* (then *Release it back to lumap*). When no camera shows up at all, plug it in and press *Look for
cameras again*.

## Who sets the camera

A webcam on Windows normally chooses its focus and how long it takes over each picture by itself.
lumap sets them for two jobs, and puts the webcam's own settings back after each:

- **A scan** holds them still, so that all its photos match. *Let lumap set the camera for a scan* in
  Settings turns that off. See [Scan the room](scan.md).
- **Hands** need short pictures, or a quick hand is a smear. *Set the camera for quick hands* in *Try
  your hands* turns that off. See [Quick hands](../interactive/hands.md#quick-hands).

One camera is set at a time. A scan or a check comes first: hands give the camera back as it starts,
and have it set again afterwards. Hands also leave the camera as it is while the show is filmed, while
its picture is content on the wall, while *Borrow a Colour* looks through it, and while it keeps the
projector's light out of people's eyes. With a *Drawing webcam*, that is the one set for hands.

If the camera is unplugged meanwhile, or lumap ends without warning, its own settings are kept on
this computer. lumap puts them back when it next starts or next sets that camera. A setting you change
in the camera's own app meanwhile stays as you set it.

Lamps flicker with the mains, and very short pictures can show that as bands. lumap looks for them,
and takes slightly longer pictures when it finds them.

## A camera on its side

A phone mounted in portrait sends the room on its side, often
between black bars. On the **Camera** card in Rig, *Rotate left* and *Rotate right* turn its picture
a quarter at a time and *Mirror* flips it; each turn also finds the black bars and cuts them off
(when the picture is too dark to tell, the bars stay as they were). The card says how the
picture is set (*turned 90 degrees, black bars cut*). Once a projector is scanned, lumap knows
which way its top is in the camera's picture: when that is not the picture's top, the card
offers *Rotate to match the projector*. The turn is kept in the show (`[camera.view]`: `turn`,
`mirror`, `crop`) and applied the moment camera pictures come into lumap, so the Camera step,
the room view, scans, checks, lab photos and recordings all see the room upright.

Turning, flipping or cutting the picture here never costs a scan. Every scan turns along in a
moment, with the names you gave, and your surfaces stay where they are. Turning the camera itself
by hand is another matter: see
[When a scan no longer fits](scan-details.md#when-a-scan-no-longer-fits).

## More cameras

When several cameras have been checked, the card says which one sees the projector's light largest.
If that is not the one in use, *Use that one* makes it the show's camera (undo takes it back).

*+ Add camera* adds a second camera (a system camera or a Wi-Fi action
camera). Each extra camera has its own *Rotate*, *Mirror*, live picture and lag, joins every
scan paced by its own lag, and is left out (with the reason said) if it fails, freezes or drops
out; one camera works exactly as before. See [Several cameras](several-cameras.md).

Each camera has a purpose, and the app says in a few words what it is:

| Purpose | In the app's words |
|---|---|
| *Main* | *Main room view (canvas, map, checks)* |
| *Second view* | *Fill blind spots & glare during scans* |
| *Audience view* | *Preview how the room looks from a seat* |
| *Drawing* | *Hand tracking & desk paint* |
| *Film only* | *Record another angle of the show* |

[Which camera does what](several-cameras.md#which-camera-does-what) says which jobs each one gets.

## Shadows from a camera that runs late

A phone camera often shows the room a second or more after it happened. lumap judges each
picture against what the projector showed when that picture was taken, so a moving show does
not read as somebody's shadow, even with a camera 1.5 seconds late.

## When a camera sees in the dark

Many Wi-Fi and network cameras have small infrared lamps. In the dark they switch to night vision:
the room is lit with light nobody sees, and the picture is black and white. lumap notices the switch
by itself and puts **Night vision** beside the camera's name for as long as it lasts. It waits ten
seconds each way, so the badge does not come and go at dusk.

**Night vision?** with a question mark means that the picture has no colour and lumap cannot tell
why: the camera may have been in night vision already when it was opened, or everything in front of
it may be grey. Hold something with a strong colour in front of it. When the colour shows in the
picture, the camera is in colour.

What still works, and what does not:

- **People, movement, hands, shadows and lights** go by brightness and shape, so lumap goes on
  looking for them. Shadows on the wall are fainter, because the camera's own lamps light them up.
- **[Beam dimming](beam-dimming.md)** compares the picture with the scan. After the switch the whole
  wall looks brighter than in the scan, so lumap may take it for somebody in the beam and keep the
  projector dark. Turn a lamp on so that the camera goes back to colour, or turn night vision off in
  the camera's own app.
- **A scan** reads stripes of light, not colours, so it goes on too. The photo it keeps is black and
  white. If the camera's lamps wash the stripes out, turn night vision off in the camera's own app
  for the scan.
- **Borrow a Colour** does not take a colour through a camera in night vision, and says so. Turn the
  camera's night light off, choose another camera, or pick the colour by hand.
- **Place by light** cannot tell its lit patches in a black and white picture. Aim by eye and press
  *Done placing*: the check goes by stripes.

In a dark room lit only by the projector, a show that goes from coloured to black and white can look
like the switch, and the badge comes though the camera is in colour. It goes about ten seconds after
the wall has colour again.

A camera whose night picture is tinted, pink or green, is not noticed: to lumap it has a colour.

## While the camera films

A film of the show can hold a webcam's exposure and gain, so that the wall keeps its colours, and can
use a bigger picture than everything else does. Press *Test shot* on the Recording card in Perform to
find what suits yours; see [Record the show](../perform/recording.md). What suits a camera is kept on
this computer, by the camera's name. The camera has its own settings back whenever it does not film,
also after a crash, when lumap next starts. While a scan runs, the scan's settings come first.

## When the camera is on

While lumap uses a camera the top bar says *Camera on* (or *2 cameras on*), in every workspace and
over a live show. Click it for what the camera is used for now, whether a film is being made, and
what may be sent on. *Turn the camera off* makes everything let go of every camera, also the ones
shown as content on the wall, which goes black; a film under way ends. The cameras stay off until
*Turn the camera on again*. A camera that was still starting when you turned it off (a phone or
a network camera can take half a minute) is closed the moment it answers, and nothing sees its
picture, even after you turn the cameras on again. While the cameras are off, looking for a Wi-Fi
camera tries nothing and says that the cameras are turned off, a search under way stops asking
the camera anything, and a picture a search or *Re-test stream* showed is taken off the screen.
*Show a small dot on the wall while it is on* puts a dot in the corner of every projector, for
guests. An action camera keeps sending, because it would not start again, but nothing looks at
its picture, and a picture it sent before is not kept.

## Where the pictures go

Camera pictures, scans and recordings stay on this computer: scans in `<show>.scan/`, takes in
`recordings` beside the show file. The camera only runs while something uses it. Three things can send a picture
further, and each is off until you turn it on:

- **The Co-Pilot.** It sends a room photo to Claude only with *Allow sending room photos to
  Claude* ticked (Settings, or the Co-Pilot panel, which says *Room photos are withheld until you
  grant consent below* while it is off). A step that needs a photo asks first, with *Allow photos
  & approve*.
- **The AI Companion.** It sees the simulated wall, not the camera, unless *Allow AI to access
  live camera* is ticked (or the *Open room* privacy tier is chosen). Then, with the AI view mode
  on the live camera and the phone remote on, a program that asks the remote for the companion's view (`/api/companion/view.png`)
  gets the camera's picture up to twice a second, whether or not anyone is talking to the
  companion. Unticking it (or the permission going off any other way), turning the companion
  off, or opening another show takes that picture down at once: the remote then answers with no
  picture until a new one is allowed. A picture also ends by itself 30 seconds after it was drawn,
  even while lumap is idle, and a link followed from another site cannot fetch it. See [the AI Companion](../developers/companion.md).
- **The lab.** `lumap --lab` serves camera photos to programs on this computer only; see
  [the lab](../developers/lab.md).

### Agreed to on this computer, for this show

The companion's camera view, *Listen through microphone* and a widget's *Allow internet fetch
(opt-in)* are agreed to on a computer, for one show. A show file someone sent you can say yes
to them, but on your computer they stay off until you tick them there: opening the show says
which are off and where to turn them on. What you tick is kept in `consents.toml` in the
settings folder, by the show file's full path, so the same show opened on another computer, or
copied to another name outside lumap, starts with them off (*Save As* takes them along). Unticking takes the
consent back. A show never saved keeps what you ticked until it is closed or saved. The shows
in your recent list when you first ran this version keep what they had, once, and only once:
`consents.migrated` beside it remembers that this was done, so a `consents.toml` that is lost
does not do it again, and one that cannot be read is kept as `consents.bad.toml` (then
`consents.bad.2.toml`) and counts as nothing ticked. The status line says so once, naming the
copy: camera, microphone and internet permissions are then off for every show until you tick
them again. A `consents.toml` that is there but cannot be read just now (another program holds
it) is left as it is: a show opened meanwhile starts with them off, and what you change is
kept once it can be read again.

Two lumaps open at once (or two windows on the same show, or the editor and a `lumap` command)
each keep only the switches they changed: before writing, each reads the book again while
holding `consents.lock` beside it and puts on it only what you turned off or on in that
window, switch by switch, so neither undoes the other's. If one window unticks the camera and
another, which still has it on, ticks the microphone, the book ends with the camera off and
the microphone on, and the other window turns its camera off too within a few seconds and says
so: the book always wins toward off, and the next open follows the book.

Only your own tick turns one of these on. *Undo* and *Redo*, a rule's step taken back, a
rule's *Try it* putting the show back after ten seconds, a widget copied or brought back, the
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

The addresses a show's rules may call are agreed to in the same way, and kept in
`this-computer.toml` beside `consents.toml`: see
[Automations](../ambient/automations.md#what-a-show-may-call-from-your-computer).

### A camera at an address waits for your yes

A network camera, a Wi-Fi camera and an action camera are each an address, and a show file
someone sent you could name any address in your home. So lumap calls none of them before
somebody at this computer has said yes to that address.

- Opening such a show asks once, in the window *This show asks for your say*, with a box for
  each camera and its whole address. The address that wakes a camera is named there too. Tick the
  ones that are yours and press **Save my choices**.
- A yes counts for every show on this computer, and lumap does not ask about that camera
  again. It opens by itself from then on, in a room that starts with the computer too. Typing an
  address yourself, or adding a camera lumap found on your network, counts as a yes.
- Your own shows from before this version are asked about once, because lumap cannot tell who
  made them. Before you leave a room to start by itself, open its show once and answer.
- Until you answer, the camera says *Waiting for you*, with **Answer now**. Its content on the
  wall says so too, on a card that names neither the camera nor its address. Nothing is sent to
  the camera, and everything else in the show plays. If you say no, the content is dark and the
  camera says *Not allowed*, with **Allow** beside it.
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
- To change an answer, open **Smart Home & Webhooks** in Controllers. *What this show may call*
  lists each camera with **Allow** and **Stop allowing**, and *Stop allowing* ends its picture at
  once. For an action camera that ends the connection as well, so to have its picture back you allow
  it again and restart the camera.
- Only a person at the computer can answer. The lab's clicks there are refused, and so are a phone's
  while it moves this computer's pointer.
- If lumap cannot write your answer to the settings folder, it counts until you close the show. lumap
  says so, and asks again next time. If the file of answers is found damaged, lumap says that too and
  asks about every camera again.
- The answers are kept on this computer and never in the show, so a show you send on takes no
  yes with it. `lumap render` goes by the same answers: a camera you have not allowed is not
  opened, and the command says so.

A webcam plugged into this computer has no address, so lumap never asks about it.

## Standard webcam vs optional dark-room depth sensors

Standard RGB webcams are what lumap uses, and they need no extra drivers, adapters, or sidecars on
Windows, macOS, or Linux.

A depth sensor for pitch-black rooms, such as a Kinect, is planned. lumap does not take a depth or
body feed yet, so in a dark room it sees only what a webcam can see.

## Use my phone

Under **Rig -> Camera**, click **Use my phone** for a step-by-step Android & iPhone webcam guide (for apps such as Camo, Iriun, or DroidCam) alongside an automatic **Check for phone camera** arrival watcher. When your phone appears as a new video device, click **Use this phone camera** once to select it and start scanning right away.
