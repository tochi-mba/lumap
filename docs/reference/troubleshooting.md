---
updated: 2026-12-29
related: [../perform/when-something-fails.md, requirements.md, ../developers/logs.md]
---
# Troubleshooting

Find the fix by what you see on the wall or on the screen.

Each entry gives the message lumap shows, when there is one, the likely causes (most likely first)
and the steps. If nothing here helps, see [Get help](#get-help) at the end.

With lumap open, **It looks wrong** above the canvas asks what you see and helps you find the cause.
Errors in the status bar, on the scan framing screen, and on the recording card also have a **Why?**
link that opens the matching section below (it stays disabled during a live show).

Before a show, the quickest check is **Go live** (`F10`): it lists what the show still needs, and
most lines have a button that fixes them. Its lines are explained in
[The go-live check](#the-go-live-check) below.

## Projectors

### Nothing on the wall

Likely causes: the projector window is not open, the projector is on another display, blackout
is on, or the master is at 0.

1. Look at the output pill on the right of the top bar. `Output: Off` means no projector window
   is open: click it and press **Turn the wall on**. `NOT FULL SCREEN` means a window does not fill
   its display: turn the wall off and on again.
2. If the line above the canvas says *The wall is black.* *Blackout is on.*, press `B` (or **End blackout**).
3. Press `F10`. If it says *Blackout is on: the wall stays dark until it is lifted* or *The
   master is at 0: nothing will be seen*, press **Lift the blackout** or **Master to full**.
4. Press `I` (**Identify**): each projector flashes its name on its wall. A name on the wrong
   wall means the projector is on the wrong display (next entry).

See [The top bar](../get-started/top-bar.md#the-top-bar).

### The window opened on the wrong display, or the pill says DISCONNECTED

`DISCONNECTED` means the display the projector was placed on is not connected (*Assigned
projector display is unplugged. Reconnect or pick another monitor.*). The go-live check says
*P1 has no display yet*.

1. Check the cable and that the projector is on, then click the output pill and **Rescan
   displays**.
2. In Rig, select the projector and pick its display under **Display**. A display that is not
   plugged in shows as *(not connected)*.
3. With several projectors, **Use every display** in Rig puts one on each display.
4. When lumap asks about a projector's display above the canvas, one press there puts it right. See
   [A projector keeps its own display](../rig/projectors.md#a-projector-keeps-its-own-display).

If the projector is missing on show day, **Open Practice wall** in the *Projector unplugged* bar
lets you rehearse on the photo of the scanned room. See [Practice wall](../get-started/wall-sim.md).

### The wall shows the Windows desktop

The projector window is not open, or Windows put its desktop on the projector.

1. Click the output pill and press **Turn the wall on**.
2. In Windows' display settings, set the projector to "Extend these displays", not "Duplicate".

### The picture is mirrored or upside down

lumap has no setting that flips a projector's picture. Projectors mounted on the ceiling or
behind a screen have their own setting for it (often called "Ceiling", "Rear" or "Projection
mode") in the projector's menu: use that. (A camera mounted on its side is a different thing:
see [The camera's picture is on its side](#the-cameras-picture-is-on-its-side).)

### A seam shows where two projectors overlap

1. In Rig, with no projector selected, press **Suggest blends** (from where the projectors are
   placed; it is greyed out until two projectors are placed) or, once two projectors are scanned, **Use measured blends** (from where their light
   really overlaps).
2. Put the **Blend check (white)** test pattern on both projectors: the overlap should be as
   bright as the rest.
3. If it is brighter or darker, put **Grey steps** on and change the blend gamma of the shown
   projector with `Alt+[` and `Alt+]` until the steps match across the seam.

See [Blending](../rig/edge-blending.md).

### The displays went to sleep or the computer locked

While a projector window is open, lumap asks Windows to keep the displays on. If it cannot,
it writes in the log: *cannot hold the displays on here: turn off screen blanking and the lock
screen for the length of the show*.

1. In Windows' power settings, set the screen and sleep to "Never" for the show.
2. Turn off the lock screen and the screen saver for the show.
3. *Nothing was drawn for 12 minutes (the computer slept or was held up)*: the show stood still
   and goes on from where it was. See [If the computer sleeps](../perform/go-live.md#if-the-computer-sleeps).

### A projector was bumped

When a scanned show opens, or when you press `F10`, lumap checks through the camera that every
projector is where it was scanned. A moved one is reported, for example *P1 has moved since its
scan: its light lands 12 px across and 3 px down from where it did ... Put it back or scan
again.*

1. Press **Put it back** beside that sentence, on the bar *The projector was bumped. Put the
   picture back?*, or **Re-align** in the go-live check or in *It looks wrong*. Two photos with
   dots on the wall, and every surface moves back onto its object in one step (**Undo** takes it
   back). When the photos cannot tell, *It looks wrong* says why and offers **Scan again**. No scan
   starts until you press it: step out of the light first.
2. *Could not put P1 back, so nothing changed* with *Only 9 of 24 guard spots could be read*:
   something or somebody covers much of the wall, or the room is too bright. Step out of the
   light, dim the room and press **Put it back** again, or scan again.
3. *Realignment fit did not improve accuracy*: the projector moved in a way two photos cannot
   undo (it was moved far, or something was moved with it). Scan again.
4. *Something in the room was moved (door), not P1: nothing changed*: one object moved, not the
   projector. Put it back where it was, or fit that surface again.
5. *The camera was moved, not P1: ...*: the scan now fits where the camera stands; the surfaces did
   not move.
6. *The wall is blacked out* or *A show is running*: lift the blackout, or stop the show, then
   press **Put it back**.
7. If it says *The camera moved since the scan*, the camera moved, not the projector: press
   **Scan again** in the go-live check. When the status bar says it too
   (*Camera moved 8 px since the scan*), its **Re-align** moves the scans to where the camera stands
   now without projecting anything, and *Scan the room again* beside it starts over.
8. *Cannot tell whether P1 has moved in this light* means daylight hides the picture: close the
   curtains or check after dark.

See [The camera](../rig/camera.md).

## Content

### A picture or film does not show

The surface is empty, or stays on an old picture, and the status bar says *No picture: ...*: the
file moved, will not open, or stopped, or a video has no ffmpeg. The wall never shows an error;
the Library's tile is magenta and black, and the canvas says why over the surface.

1. Point at *No picture: ...* in the status bar, or select the content, to read the reason.
2. If it says *This photo is not all there yet. lumap will try again when the copy has finished.*,
   wait for the copy to finish: lumap checks again by itself and shows the photo once it is all
   there. If a copy stopped for good and the file does not change for a minute, lumap shows the
   part that arrived rather than leaving the surface empty.
3. If the file moved, press **Relink file...** in the Library's row (or **Relink file…** in the
   inspector) and pick it again. If its drive was unplugged, plug it in: lumap shows the picture
   again by itself.
4. If it is a video, see the next entry.
5. If a film says *This film ends at ... of ...: the file looks cut off. Copy it again.* (with a
   warning icon in Design and on the phone remote's trouble line), the copy or download stopped
   before the end. Copy the whole film back: in a live show the wall shows no words and keeps the
   last picture up (or loops as set), and lumap plays the full film once the file is replaced.

### A video will not play

The inspector says *ffmpeg was not found, so this video cannot play.*, and the go-live check
says *Video needs ffmpeg, and lumap cannot find it*.

lumap looks for ffmpeg in this order: the **ffmpeg path** in **Settings > Video** (or the
`LUMAP_FFMPEG` environment variable), an `ffmpeg` folder beside `lumap.exe` (the installer puts
it there), and then the `PATH`.

1. Press **Open Settings** in the inspector.
2. If it says *ffmpeg not found: video cannot play.*, press **Browse…** and pick `ffmpeg.exe`,
   or reinstall lumap, which brings its own.
3. When it says *ffmpeg found (...): video plays.*, the video plays.

See [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from).

### No sound

Songs and ambient sounds need `ffplay`, which comes with ffmpeg. The go-live check says *The
music needs ffplay beside ffmpeg, and lumap cannot find it*; the health pill says *Sound: no
player*.

1. Put `ffplay.exe` in the same folder as the ffmpeg lumap uses (the installer's ffmpeg folder
   has it).
2. If the music level only changes from the next song (*from the next song* beside **Music
   level**), lumap's own mixer could not open a sound output. Check that Windows has a sound
   output and that no other app holds it alone, then reopen the show.
3. A song row with *This file is missing* lost its file: add the song again.
4. If the sound stops during a show and the status line says *The sound stopped reaching the
   speakers, so lumap started it again. If they were unplugged or switched off, plug them back
   in and the sound comes back by itself.*, the speakers or headphones went away (unplugged,
   switched off, or a wireless one out of range). Plug them back in or switch them on: lumap
   tries again every second or so and the sound comes back without reopening the show. The
   show's picture and cues go on meanwhile, and closing lumap or opening another show is
   never held up by it. *Room audio:* or *The companion's voice:* in front says that it was
   those sounds that were lost.
5. *lumap cannot reach the speakers and keeps trying. Check that they are on and chosen in the
   computer's sound settings.* means `ffplay`, which plays lumap's sound, would not start or
   closed at once. Switch the speakers on and choose them there: lumap tries again every second
   or so while something plays, and the sound comes by itself. If it does not, look at item 1:
   `ffplay` may be gone or blocked. With no sound output at all, lumap may say the sentence of
   item 4 instead.

### The show stutters

The status bar says *The computer is busy: playing at 14 fps*, and the go-live check says *The
computer is busy (running at 14 fps ... - close heavy apps before going live)*, naming the
heaviest content.

1. Close other heavy apps (browsers with video, games, screen recorders). After the show,
   `lumap logs why` says whether other programs had the processor
   ([lumap stopped, froze or closed by itself](#lumap-stopped-froze-or-closed-by-itself)).
2. Hover the frame-rate readout in the status bar: *Heaviest sources* names what costs the most.
   Use a lighter look there, or a smaller video.
3. Plug a laptop in: on battery, Windows slows the graphics card.

### A Spout sender is not found

The Game Mode card says *Waiting for Spout sender "lumap-game"…*.

1. Start the game or app first, and check its Spout sender name matches (leave the name blank
   to take the active sender).
2. If it says *Waiting for "lumap-game": Ambient Mode is covering the wall.*, hide the ambient
   scene (`A`).

See [The game kit](../developers/game-kit.md).

## Camera and scan

### "Starting the camera" never ends

The camera card says *Starting the camera…* and then *The camera did not start.*, or the scan
stops with *The camera did not start (...). If it is a phone, check it is unlocked and still
linked to this computer, then scan again.*

1. Check that no other app has the camera (Zoom, Teams, OBS, the Windows Camera app). The scan's
   pre-flight card says *Camera is busy in another app* when it can tell.
2. In Windows, open Settings, then "Privacy & security", then "Camera", and check that camera access is
   on and desktop apps may use it.
3. Unplug the camera and plug it in again, then press *Retry camera*. lumap also keeps trying by itself.
4. With no camera at all (*No camera detected*), you can still map by hand: **Manual 4-corner
   pin**.

### The camera card says "The computer did not say which cameras it has"

lumap asks the computer for its cameras the first time Rig opens and when you press **Refresh**. A
camera driver that does not answer (often a phone's webcam app or another virtual camera) could
make that question hang. lumap gives up after 5 seconds and says *The computer did not say
which cameras it has (...)*. The cameras it found before stay in the list, and a camera that is
already running keeps running.

1. Press **Refresh** to ask again.
2. If it keeps happening, close the phone's webcam app or unplug the camera that was plugged in
   last, then press **Refresh**.
3. If that does not help, restart the computer: a driver that stopped answering often comes
   back after a restart.

### A phone camera stops, freezes or shows black

A phone used as a camera stops sending pictures when it locks, sleeps or gets hot. lumap says
*Waiting for the camera - wake the phone and open its camera app*, or *the camera is sending
no picture. If it is a phone, its camera has paused: check it is unlocked, not too hot, and that
no other app took it*. The camera's pill says *frozen*, *black*, *paused* or *no new pictures*, and lumap opens a
camera that froze or went quiet again by itself.

A phone's Wi-Fi webcam can also freeze with its connection still open: the picture on the wall
stops moving. lumap waits before it does anything, because a phone on Wi-Fi often pauses for 10
or 15 seconds and carries on by itself, and a phone asked to connect again may be slow to
answer or refuse. While the camera is open in Rig, the scanner or the trackers, lumap's
camera watch handles it. When the camera is only shown as content on a surface, the content
waits until no new picture has come for half a minute. Then it keeps the last picture on the
wall, says *the camera has stopped sending pictures. lumap is starting it again by itself*,
and opens the camera again. The first time this happens it opens the camera at once. If the
camera goes quiet again, lumap waits 8 seconds before it opens it again, then 16, then 32, and
then a minute each time, however long the camera ran in between. The waits start again from
the beginning once the camera has run for ten minutes, or has dropped out for some other
reason after running for half a minute.

A frozen phone app can also keep sending the very same picture over and over. The content treats
that the same way: after half a minute of exactly the same picture it says *the camera is frozen
on one picture. lumap is starting it again by itself* and opens the camera again. If the camera
comes back with that very same picture, lumap takes it to be showing something that really does
not change, such as a still slide on a capture card, and leaves it alone until its picture
changes. A camera pointed at a still, dark room is never taken for frozen, because the noise of
its sensor changes every picture a little.

A Wi-Fi action camera is never opened again because it went quiet. It gives its picture once
each time it is switched on, so a pause on its Wi-Fi is waited out with the last picture up. If
the camera really has stopped, lumap says so and asks you to switch it off and on again.

Looking for a Wi-Fi action camera with the camera finder never spends its one picture: a camera
whose picture lumap already shows, or is opening at that moment, is not asked anything (the
finder then says to try again in a few seconds), and once its control channel answers,
nothing more is asked of it than whether its stream is there.

1. Unlock the phone and keep its camera app open on screen.
2. Keep it plugged in and out of the sun.
3. Check the phone and the computer are on the same Wi-Fi (*Phone or Wi-Fi camera looks
   offline*).

lumap waits for the picture by itself: a scan or a recording carries on as soon as it arrives.

### The scan stops at "Fix the camera first"

The first photos showed a view that would spoil the scan. The sheet says why, for example *The
projection runs off the left of the camera's view* or *The projection fills only 12% of the
camera's view*.

1. Move or turn the camera until the outline sits well inside the picture.
2. Hold still: the scan checks again by itself, or press **Check again**.
3. **Scan anyway** scans with the view as it is; parts the camera cannot see are missing.

### The scan fails in daylight

*Daylight washes out about 40% of what the projector lights* or *Daylight washed out the pale
surfaces: close the curtains or scan after dark.*

1. Close the curtains, or scan after dark.
2. Or tick **Scan carefully (slower, for daylight)** on Rig's **Camera** card, or press **Try
   again carefully (slower, for daylight)**. It takes two or three times as long.

### lumap could not find the flat faces in this scan

*lumap could not find the flat faces in this scan, so it shows what it found by colour. A scan with
less daylight usually helps.*

Under 60 % of valid readings lay on flat planes, so lumap kept the colour-based surface finder
instead of geometry-based planes.

1. Reduce daylight or room lamps and press **Scan again** (or tick **Scan carefully (slower, for
   daylight)**).
2. Make sure the camera is steady, in focus, and sees the whole lit area.
3. Open **Scan details** on the finished scan sheet to inspect the reading share, curved and unread
   counts, and per-face error in projector pixels. You can still draw or merge outlines by hand.

### Outlines land beside the real edges

1. Check the camera did not move since the scan (the status bar offers **Re-align**).
2. Drag the corners onto the real edges by hand: a scan places the projector, your corners
   place the surface.
3. Scan again with the camera nearer, so the projection fills most of its picture.
4. If the scan says *"Depth not sure: the walls did not line up with the edges in the photo. Shapes are kept flat. Scan again from another spot for depth."*, lumap refused the two-scan depth because a wall disagreed with its straight photo edges by more than 3 degrees. Your flat shapes remain usable; scan again from another spot (with clear room edges visible) for depth.

### The camera's picture is on its side

A phone in portrait sends the room on its side. On Rig's **Camera** card, press **Rotate left**
or **Rotate right** (and **Mirror** if needed). See [The camera](../rig/camera.md).

### A Wi-Fi camera didn't expose a standard stream or fails to connect

1. **Password prompt (`Needs the Wi-Fi password printed on the camera`):** Some camera hotspots (`ZC_M11_*` and similar body cameras) have a password. Click **Use 12345678** (the most common printed default) or type the password printed on the camera, then click **Connect**.
2. **`Camera didn't expose a standard stream` (for example port 8899):** Many budget Wi-Fi cameras use a proprietary encrypted mobile-app protocol instead of standard RTSP or MJPEG. Click **Copy probe report** to copy the port details, try **Enter custom RTSP/HTTP URL manually** if you know the camera's URL, plug the camera in over USB PC-Cam/Webcam mode if supported, or use your phone via **Use my phone**.
3. **ONVIF or RTSP login (`asked for a username and password`):** Open the **Network camera / URL** tab under **Wi-Fi cameras** (or **Edit / Re-test** on the camera's row) and enter the **Username** and **Password**. Tick **Remember it on this computer** to type it only once.
   - The row says *needs its password* when the camera did not take the one lumap has. lumap does not send it again by itself: type the right one and press **Use this password**.
   - When this computer's password store did not give lumap the password, sign in to the computer as the person who saved it, then press the retry button on the camera's row, or type the password again. See [the password of a network camera](../rig/action-camera.md#the-password-of-a-network-camera).
4. **Offline after setup:** Check the camera is powered on and on the same network, and make sure Windows did not auto-switch back to your home router Wi-Fi.
5. **There is no button to join the camera's Wi-Fi:** this computer has one Wi-Fi adapter and it is on your own network. Plug in a second one, or join the camera in Windows yourself.
6. **lumap says "Windows did not join ..." (or "Connected" and then finds no camera):** lumap waits up to about 15 seconds for Windows to connect and get an address before saying **Connected** or probing. If it says *Windows did not join ...*, the password may be wrong, or the camera may be too far away: the password box stays open so you can check it and try again, and any new profile lumap added for that failed join is removed. If it still finds no camera after **Connected**, check in Windows which network the adapter is on.

Every message and what to do about it: [If it does not work](../rig/action-camera.md#if-it-does-not-work).

### A night-vision camera shows black and white or washes out scan stripes

1. **Borrow a Colour cannot pick a colour:** Cameras using infrared (IR) night vision send a
   black-and-white picture. Turn night vision off on the camera, or press **Choose another camera**
   to switch to a colour camera on **Rig**.
2. **Visible scan stripes wash out:** Bright 850 nm or 940 nm IR LEDs can flood the wall in
   monochrome light. If the scan fails, turn night vision off on the camera for the scan, then turn
   it back on afterwards for dark-room tracking.
3. **Wrong Night vision badge:** Open the camera's row in **Rig** and set **Night vision** to
   **Find out by itself**, **On**, or **Off**. Automatic detection waits 10 seconds before changing
   state so a brief flicker cannot flip it mid-show.

## Control

### A MIDI controller is not listed or stops answering

The MIDI card says *No MIDI controller found. Plug one in: it shows here by itself.* or *Controller
unplugged* (and then *Controller back* when plugged in again).

1. Plug it in (directly, not through a hub if you can) and wait a few seconds, or press
   **Refresh MIDI ports**.
2. Close other apps that may hold it (a program for making music, the maker's own editor).
3. If it says *The MIDI port did not open*, choose it again under **MIDI port** and press
   **Open MIDI port**.

See [MIDI learn](../perform/control.md#midi-learn).

### OSC messages do not arrive

1. In Perform, **Control** tab, open **Control from other apps (OSC)**. *Not listening* means
   press **Start listening**.
2. *OSC port 9000 is already in use by another app. Change it in Perform > Control.* means another
   program took the port.
   DS4Windows' own OSC server often uses 9000 or 9001: turn it off, or give lumap another port
   (`lumap show --osc-port 9100`).
3. Messages from another computer need **Accept messages from other devices on this network**
   ticked, and Windows Firewall must let lumap receive on that port.
4. The card counts what arrives (*Listening on port 9000: 3 messages received*). If the count
   does not move, the messages are not reaching lumap. If a message is mistyped or refused, the
   status bar shows the count and the last refusal, and the sender gets `/lumap/error` with the
   same sentence.

See [OSC](../perform/control.md#osc).

### The phone remote's page will not open

Click **My phone can't open it** under the QR code in **Phone remote**: lumap checks whether any phone has reached the port yet, whether Windows Firewall is blocking it on private networks (with **Fix it** to allow lumap on private networks only and **Remove the rule** beside it), and which network the code points at.

1. The phone must be on the same network as the computer. Turn off mobile data or a VPN on either, or open **Mobile hotspot** on the computer when a guest Wi-Fi keeps devices apart.
2. Under **Remote network**, pick the network the phone is on (or **Rescan networks** after
   joining another Wi-Fi). *Automatic* may pick a virtual network on a machine with WSL,
   Hyper-V or Docker.
3. Windows Firewall must let lumap accept connections (allow it on private networks only).
4. The page says *lumap cannot be reached* when the computer stopped answering; it reconnects
   by itself.

### The phone remote asks for a PIN

Type the six digits shown as *Pairing PIN* under **Phone remote** in lumap, or scan the QR code
again. After five wrong PINs it takes no more for 30 seconds, and for longer each time after
that: wait, or scan the code, which needs no PIN.

### The phone's screen goes to sleep

Tap the page once (*Tap once to keep the screen on*); it then says *Screen stays on*.

1. Over **HTTPS**, lumap requests the browser Wake Lock. If the browser refuses it (for example because of battery saver or a tapped-through self-signed certificate), tapping the page falls back to a silent looping clip.
2. Over plain **HTTP**, browsers do not provide the Wake Lock API, so the page relies on that silent looping clip started by your first tap. Leaving the page pauses it and returning tries to resume it.
3. If the phone still sleeps, check that low-power / battery-saver mode is off, or open the HTTPS link. If a browser still withholds Wake Lock after tapping through the certificate warning, the remaining option is a certificate the phone trusts (a profile on iPhone, or a user CA on Android).

### Hold to talk is missing or stops on the phone

1. **Missing button on plain HTTP:** *Hold to talk* requires a secure context (`https://` or `localhost`). On plain `http://` the Ask tab hides the button and shows **Open the secure page** when lumap's HTTPS port is open.
2. **Missing button even on HTTPS:** If a phone browser reports `window.isSecureContext` as false after tapping through the certificate warning, *Hold to talk* stays hidden instead of showing a broken button or looping back to the same page. Install a certificate the phone trusts (a profile on iPhone, or a user CA on Android), or type in the box instead.
3. **Errors while talking:**
   - *The microphone is not allowed on this page. Type instead.* -- allow microphone access in the browser's site settings for this address.
   - *No microphone was found on this device. Type instead.* -- check that the phone has an active microphone not held by another app.
   - *Speech recognition could not reach its service. Type instead.* -- the browser tried to reach its online speech service and failed (common on offline LANs). Type instead or check local speech support.
   - *Voice recognition is not available for this language. Type instead.* -- the device language is unsupported by the browser's speech engine.
   - *Voice is not available locally on this browser. Type instead.* -- on-device recognition is unavailable; download the browser's local language pack or type instead.
   - *Voice could not start on this page. Type instead.* -- the browser refused to start speech recognition (retry or type instead).

### Notifications

Nothing shows on the wall, only an app's name appears, or a notification looks dimmer than expected.

1. **Nothing comes up:** check that no show is running, blackout is off, and Focus / Do Not Disturb is off. Then press **Send test notification** in **Ambient**.
2. **Only the app's name comes up:** pick **Words** for that app under **What each app may show**, or turn off **Friends are here** (which keeps every notification to its app's name until the next morning).
3. **Only a faint glow appears:** the room is inside [quiet hours](#quiet-hours) (23:00 to 7:00 by default). Safety alerts still show their words.
4. **Notifications stopped arriving:** lumap restarts the reader by itself. If it keeps stopping, **Room health** at the top of **Ambient** reports it.

See [Notifications on the wall](../ambient/notifications.md).

### AI Companion

The companion stays silent, shows *Voice is not working*, stays asleep, or does not appear on the wall.

1. ***Voice is not working*:** the speech helper could not start. The companion keeps answering in speech bubbles while voice is unavailable.
2. ***The voice stopped answering and is being started again*:** on Windows, lumap ends a stuck speech helper and restarts it by itself. The interrupted line is skipped and the next reply is heard.
3. **No reply or asleep:** check that *Enable AI Companion* is ticked, *Pause during running shows* is not hiding it while a cue list runs, and [quiet hours](#quiet-hours) are not muting spoken replies (during quiet hours it answers in writing). If no outside AI answers within 15 seconds, or *Companion day limit* is reached, the card explains why.
4. **Missing on the wall:** check *Target projector* and any dead zones you marked. With *Auto-avoid blurry zones*, *Auto-avoid shadows*, or *Auto-avoid cluttered areas* on, look for the *Best AI spot* marker on the canvas.
5. **A guest's message was ignored:** messages from a guest's phone containing words such as `save`, `delete`, `scan`, `camera`, `blackout`, `go live`, or `undo` are refused before the companion sees them.

See [AI Companion](../interactive/companion.md).

## Files and updates

### A show will not open

lumap says which file, and why, in a sentence. Nothing it offers changes or deletes the file.

- When lumap was started with the show (a double-click on the file, or `lumap show`): lumap
  still opens, on the welcome page, with a card at the top that begins *Could not open*. The
  card has a button for each thing that is left: *Open the autosave from …* and *Open the
  earlier version from …* (each only when lumap has one for that file), *Choose another show*
  and *Start a new show*. What opens from an autosave or an earlier version is not saved yet:
  the file that would not open stays as it is until you save over it, and lumap first keeps a copy
  of it with the earlier versions. When it cannot keep one, it does not save over the file and
  offers *Save as a copy*. Nothing goes live and no
  projector window opens until a show has opened.
- When you open it from inside lumap (the Menu, the recent list, or a file dropped on the
  window) while no live show is running: lumap brings up the same *Could not open* card with all
  available recovery buttons while keeping the show that was open underneath (press `Escape` or
  *Continue editing* to return to it). If a live show or playlist is running, a message says
  what went wrong without interrupting playback. Once the repaired file opens successfully, its
  *could not be opened* mark in *Recent shows* clears automatically.
- If lumap restarts after a graphics stall and the show file no longer opens, nothing goes live
  and no projector shows the demo.

What the reasons mean:

- *The file is damaged*: something in it is not written the way lumap writes it. Open the
  autosave or an earlier version from the card.
- *The file is not there any more*: it was moved, renamed, or its drive is unplugged. Plug the
  drive in, or choose **Menu > Open** and find it.
- *This show was made with a newer lumap*: update lumap. If you open its autosave or an earlier
  version instead, saving asks first, as it would drop what the newer lumap wrote: choose *Save as
  a copy*.

For an expert, *Details for an expert* on the card (and the end of the message) has the
parser's own words; the same goes to the log.

1. Run `lumap validate show.lumap.toml` in a terminal. When the file cannot be read, it says where
   and why, as `show.lumap.toml:14:9: ...` (line 14, column 9). When it can be read, it lists what
   is wrong by the name of the surface, projector, content or cue, without a line.
2. A show saved by an older lumap is upgraded when it opens; `lumap migrate show.lumap.toml`
   rewrites the file in the current format.

### I broke my show

**Menu > Earlier versions…** lists older copies lumap kept by itself, each with a picture. Press
*Put this one back*: see [Earlier versions](../get-started/files.md#earlier-versions).

### Recover after a crash

When an autosave holds edits the show does not, lumap asks *Recover autosave?* with when it was saved.
**Recover** opens it (save to keep it), **Discard** keeps the show as it was. Autosaves sit
beside the show as `<name>.autosave`; a show that was never saved has its own in the settings
folder. lumap only asks after it ended with edits nobody saved or gave up: *Quit without saving*
deletes the autosave, except while the show's own file does not open or its drive or folder is away:
the autosave may then be all there is of it.

When the folder of the show cannot be written (it is read-only, the disk is full, or a network
folder went away) lumap says once that it cannot save a safety copy next to your show, and keeps
the autosave in its own folder instead (`safety-copies` beside the settings). It is offered the
same way when you open the show again. Use **Save As** and choose another folder to keep the
show. lumap tries the show's folder again by itself, within seconds at first and then after longer
and longer waits, up to every 5 minutes, and when it works the status line says *Safety copy
saved*. During a show it leaves that folder alone until the show ends, so the picture never waits for
it more than once; what you change live is in the safety copy and goes into the show's file then.

If **Save** says the file is in use by another program, a sync tool such as OneDrive or an
antivirus was holding it: lumap has already tried three times over about a second (once during a
show, so the picture never waits for it). Wait a moment and press Save again, or save somewhere
else.

Saving a show over another show's file with *Save as…* never deletes that file's autosave,
which may be the only copy of edits another window had not saved. It is set aside as
`<name>.replaced.autosave` and offered the next time that file is opened, saying that
another show was saved over the file and that it is the unsaved work of the show the file
held before. **Recover** then puts that older show in place of the one open, so save it under
another name to keep both.

With one show open in two lumap windows, saving in one never deletes the autosave the other
window wrote: each window deletes only its own. The other window's is set aside as
`<name>.other.autosave` and offered once, the next time the show is opened, saying it is the
unsaved work another window had. If that window saves or autosaves again later, the copy set
aside goes, so work that was kept since is never offered a second time. A window's own
autosave never writes over another window's either: that one is set aside first, and if it
cannot be, the status line says your changes are not being kept by themselves until you save.

### lumap cannot save a safety copy next to your show

If the show's folder is read-only, full, or disconnected, lumap shows one notice: *lumap cannot
save a safety copy next to your show: the folder cannot be written (or the disk is full). Your
work is still open. The safety copy is now kept in lumap's own folder.*

- Press **Save somewhere else...** to move the show to a writable folder, or fix the folder
  (free space, reconnect the drive, or check permissions) and press **Try again**.
- lumap backs off instead of retrying every frame (5 seconds, doubling up to 5 minutes) and keeps
  the safety copy inside `%APPDATA%\lumap\autosave-fallback` on Windows. The next time you open
  the show, lumap finds that copy and offers **Recover**.
- During a live show, no card covers the lock bar: only a small status mark shows, and the notice
  waits until the show ends.
- In a playlist, live projector, ambient, and rule changes made on a show whose folder cannot be
  written are kept in memory and in lumap's safety copy folder without holding up the next show.
  If lumap's own folder cannot be written either, closing warns you before those changes are lost.

### The file is in use by another program (often OneDrive)

When you press *Save* (`Ctrl+S`) and another program (often OneDrive, Dropbox, or a virus scanner)
holds the show file open, lumap retries three times over about a second. If it is still held,
lumap leaves the old file intact and shows *The file is in use by another program (often OneDrive).
Wait a moment and press Save again, or save somewhere else.* Wait a moment for the sync or scan
to finish and press `Ctrl+S` again, or use **Save as...** to write to a folder that is not being
synced.

### lumap stopped, froze or closed by itself

lumap keeps a log of every run, and can read it for you.

1. Open a terminal and run `lumap logs why`. It says how the last run ended (closed, crashed,
   stood still and was ended, or lost power), the first error, what was slow, and whether other
   programs had the processor.
2. *hung, then was killed* names the part of lumap that stood still and what was waited for. When
   it names the camera, see [A phone camera stops, freezes or shows black](#a-phone-camera-stops-freezes-or-shows-black).
3. *Other programs used ... % of the processors* means lumap was short of processor: close the
   other programs before the show.
4. To send it to somebody, choose **Menu > Help > Save a report** in lumap, or run
   `lumap logs report --out <folder>`. It makes a folder with the logs and the verdict, with your
   user name, file paths and tokens taken out. Read it before you send it.

[The logs](../developers/logs.md) says what is in the files.

### Media moved

The go-live check says *Missing on the disk: ...* with the path. Press **Choose content**, then
**Relink file…** in the inspector. *Cannot be shown: ...* means that the file is there and will
not open: see [A picture or film does not show](#a-picture-or-film-does-not-show).

### An update will not install

Updates never install during a show or with a projector window open (*Close projector windows
and leave show mode to check for updates.*). If a download fails it is offered again
(*Download of lumap 0.14.0 failed (...); try again from the status bar.*). Otherwise download
the installer from the [releases page](https://github.com/tochi-mba/lumap/releases/latest) and
run it.

## After a restart the room did not come back

lumap starts with Windows only when the open show has **Settings > Keep the room running > Keep
the room running (start with Windows)** ticked, and the show is saved. The status bar then shows
*Keeping room*.

1. Open the show, save it, tick the setting.
2. If it says *Windows starts lumap with another show (or the last one opened)*, tick it again
   for this show.
3. A red line under it (*the start-up list could not be changed: ...*) means Windows refused:
   see the log.
4. Windows must sign in by itself after a power cut for lumap to start: set the computer to sign
   in automatically, or sign in.

See [After a restart: keep the room running](../ambient/after-a-restart.md#after-a-restart-keep-the-room-running).

## Last night's show did not all come back

**Put last night's show back on the wall** says what it did beside the line about the wall until
you press **Noted**.

- *Turn on the projector. It starts by itself when it appears.* The projector's display is off
  or unplugged. Turn it on: its window opens there by itself. Nothing opens on the laptop's
  screen meanwhile.
- *Displays changed. Press Identify in Rig to flash each display and pick where each projector
  goes.* Two displays have the size the projector had, so lumap would not guess. In Rig, press
  **Identify** and pick the projector's display under **Display**.
- *... has moved since its scan. Put it back or scan again.* The quiet check found the
  projector's light where the scan saw none. Press **Put it back** beside the sentence (two
  photos with dots, see [A projector was bumped](#a-projector-was-bumped)), or scan again.
- *Blackout is on, so lumap did not check that the projector has not moved.* End the blackout,
  then press **Check position**.
- *There is no camera, so lumap could not check that the projector has not moved.* Plug the
  camera in, then press **Check position**.
- *Last night's cue is back without its music. GO on the first cue starts the music.* The
  song does not start when the cue comes back; run the first cue to hear it from its beginning.
- Show mode is off: that is on purpose. Press **Go live** when you are ready.
- The card is missing from the welcome page: the show was never saved, or *Start fresh instead*
  hid it. Open the show from **Open a show** instead.

See [The next evening](../ambient/after-a-restart.md#the-next-evening).

### A show will not open at start-up

If a show fails to open at start-up (double-clicking a file, or `lumap show --start-up`), lumap
opens on the welcome page with a card at the top instead of closing quietly. On a show start-up,
the projector stays dark and the card appears on the laptop screen only.

The card names the file and explains the problem in plain words:

- **The file is not there any more:** it was moved, renamed, or its drive is unplugged. Reconnect
  the drive or press **Choose another show**.
- **The file is damaged:** something in it is not written the way lumap writes it. Press **Open the
  autosave** (shown when one is found), **Open an earlier version** (shown when the `.history`
  folder has a copy), or **Start a new show**.
- **This show was made with a newer lumap:** update lumap to open it.

The broken file is never changed or deleted, and stays in *Recent shows* marked *could not be
opened* until it opens successfully again. Open **Details** on the card to read or copy the
technical message (including the line and column when available). The same message is written to
the run log. Replaced autosaves and history copies belonging to an earlier show that used the
same file name are never offered.

## Shows, party and night

### Party

**Party now** will not start, waits silently, or shows a warning before going live.

1. **No mapped room:** press **Scan my room** to scan the wall (the party question returns afterwards), or **Use the whole wall for now** to start without a scan.
2. **No projector:** plug the projector in with Windows set to *Extend* (`Win+P`). You can also start in a window here and the party moves to the projector when you plug it in.
3. **Nothing plays or the wall waits:** after 20 quiet seconds the look waits until music starts again. When picking **My songs...**, both `ffmpeg` and `ffplay` are required (see [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from)).
4. **Guest phones cannot open the code:** make sure **Let guests join with their phones** is ticked and guests are on the same Wi-Fi, then see [The phone remote's page will not open](#the-phone-remotes-page-will-not-open). Press **Show the guests' code** on the top bar for latecomers.
5. **Party now is greyed out:** unlock the editor to leave a live show first. If your computer is on battery, plug it in before the night starts.

See [A party right now](../perform/party.md).

### Light up my wall

The guided first show (**Light up my wall**) cannot find a projector, cannot see the wall through the camera, or cannot save.

1. **No projector is there:** plug it in, press `Win+P`, and choose *Extend*. If it stays dark on the wall, press **No light on my wall** for tips or **Try another display** when more than one display is free. With no projector at hand, **I have no projector here** continues on the [practice wall](../get-started/wall-sim.md).
2. **The camera needs turning or sees nothing:** follow the on-screen direction and wait for it to continue, or press **Good enough** to keep going. If the camera fails or none is connected, press **Look again** or **Go on without a camera** and drag the four corners manually (`Tab` and arrow keys work too).
3. **Cannot save the show:** lumap saves to the `lumap` folder in your documents each time you pick a picture. If that folder cannot be written, what plays stays on and **Save it somewhere else** lets you choose another folder.

See [Light up your wall](../get-started/first-light.md).

### Quiet hours

Between 23:00 and 7:00 (by default), flashes, notifications, companion cards, and items cast from a phone are held to a faint glow, and sounds, controller buzz, and the companion's voice are muted (it answers in writing).

1. **Change or turn off the hours:** open **Evening wind-down** under **Room behaviors** and adjust *Quiet hours*, *Quiet from*, and *Quiet to*.
2. **Let everything through tonight:** press **Lift it for tonight**. Press **Quiet again** to restore the quiet hours early.
3. **Let one alert through:** pick it under *Let through*. Safety alerts you listed yourself are never held unless the wall is blacked out.
4. **Why it stayed quiet during the day:** a sleeping room is quiet at any hour until woken. A live show, a game, or pressing *On Now* during quiet hours is not held.
5. **No hours are kept:** lumap uses this computer's local clock and says so if local time is unavailable.

See [Quiet hours](../ambient/room-switch.md#quiet-hours).

## The go-live check

**Go live** (`F10`) opens *Before you go live* (*Ready to go live* when every line is ticked).
When it is ready the button says **Go live now**. The lines are advice: **Go live anyway** is there
when some are not ticked. The `?` beside a line opens the page that explains it.

| Line you may see | What to do |
|---|---|
| *No projectors yet* / *Every projector is off in show mode* | **Open Rig**: add a projector in Rig, or turn one on in show |
| *P1 has no display yet* | **Place on free displays** when enough are free, or **Open Rig** and pick one |
| *No surfaces yet* | **Open Design**: add a surface in Design |
| *1 surface still shows a test pattern* | **Choose content** |
| *Video needs ffmpeg, and lumap cannot find it* | **Open Settings**, see [A video will not play](#a-video-will-not-play) |
| *Not saved yet: lumap keeps a draft until you save* / *Unsaved changes* | **Save the show** |
| *No cues: GO has nothing to fade to* | **Store the first cue** |
| *The music has lost a file: ...* | **Open the music** |
| *The music needs ffplay beside ffmpeg, and lumap cannot find it* / *The ambient sound needs ffplay ...* | **Open Settings**, see [No sound](#no-sound) |
| *The room scan of ... is missing. Scan the room again.* | **Scan again** |
| *The black bars were cut off when the room was scanned ...* | **Cut the bars again** |
| *Not checked with the camera since the scan* | **Check with the camera** |
| *Moved since the scan: P1 (12 px)* | **Re-align** |
| *The camera moved since the scan* | **Scan again** |
| *Projector position not checked since opening* | **Check position** |
| *Something stands in the light of ...* | Step out of the light, then **Check position** |
| *The show will not be recorded: ...* | **Open Settings** (ffmpeg) |
| *There is no camera: the show is recorded from when one is connected* | **Open Rig**, or plug one in during the show |
| *The camera's picture is stuck, so a film of the show would stand still* | **Open Rig**; open the phone's camera app again, or unplug the camera and plug it back in |
| *The wall is burnt out in the camera's picture: press Test shot* | **Not yet**, then *Test shot* on the Recording card in Perform, and *Set the camera for the film* |
| *The camera does not see the wall, so a film would not show the show* | **Open Rig**, then turn the camera to the wall |
| *Blackout is on: the wall stays dark until it is lifted* | **Lift the blackout** |
| *The master is at 0: nothing will be seen* | **Master to full** |
| *Missing on the disk: ...* | **Choose content**, then relink |
| *Cannot be shown: ...* | **Choose content**, see [A picture or film does not show](#a-picture-or-film-does-not-show) |
| *An ambient sound has lost its file: ...* | **Open Ambient** |
| *OSC is not listening: ...* | **Open Control**, see [OSC messages do not arrive](#osc-messages-do-not-arrive) |
| *The MIDI port did not open: ...* / *2 controls mapped, but no MIDI port is open* / *The MIDI controller ... is no longer connected* | **Open Control** |
| *The laptop is on battery: plug it in before the show* | Plug it in. **Open Settings** has *Power & battery* |
| *Eco is on (...)* | **Open Settings** |
| *This show waits for your say on 2 things: they stay off during the show* | **Answer now** |
| *Camera trouble: ...* | **Open Rig** |
| *The computer is busy (running at ... fps ...)* | See [The show stutters](#the-show-stutters) |
| *... uncovered, guests will see it* | **Cover** (see [Screens and windows](../design/screens.md)) |

## My pictures went dark after the show

When a made show ends, clears, or is rebuilt, lumap restores your own surfaces' opacities (and
leaves your content alone when **Keep my surface content** is ticked on **Show maker**). If a
surface moved after making the show, **Beat & energy** (or **Show maker** without songs) marks it
*Out of date* and says *The show was made before you moved `<surface>`. Make it again to follow it.*
with **Make it again**.

## Copy or paste does not reach another program

If pressing a **Copy** button shows *Copied* in lumap but pasting in another program gives nothing
(or pasting into a lumap text box does nothing):

1. Check that you are running a build with clipboard support enabled (`eframe`'s `clipboard`
   feature in `Cargo.toml`; `cargo xtask check-docs` fails if it is missing).
2. On Linux, check whether another program or clipboard manager is holding the selection, and note
   whether the session is Wayland or X11 (`echo $XDG_SESSION_TYPE`).
3. If an invite link needs to reach a phone quickly, lumap never copies links by itself: press
   **Copy link** on that row and paste it where you want to send it.

## Get help

Ask on [GitHub issues](https://github.com/tochi-mba/lumap/issues). Attach:

- the show file (`.lumap.toml`), and say which lumap version you run (the welcome screen and
  **Menu > Check for updates** show it);
- the output of `lumap validate show.lumap.toml`;
- a frame from `lumap render show.lumap.toml --out frames/`, if the problem is what the wall
  shows;
- the report on the run that went wrong: **Menu > Help > Save a report**, or
  `lumap logs report --out <folder>`. lumap writes two files per run to
  `%LOCALAPPDATA%\lumap\logs` (paste that into the Explorer address bar), named
  `lumap-<date>-<time>-<number>.log` and `.jsonl`; the newest 20 runs are kept, and a run that
  died is kept apart from them.

**Warning:** before you share a show file, take out the camera's device name: the `device = "..."`
line under `[camera]` (and any under `[[camera.views]]`) can name your camera or phone.
