---
updated: 2026-12-22
related: [several-cameras.md, camera.md]
---
# Wi-Fi cameras

Use a camera that has no cable to this computer: one with its own Wi-Fi, or one on your network.

**Warning:** A camera's own Wi-Fi has no internet. While this computer's only Wi-Fi adapter is on it, everything that
came over your own Wi-Fi stops: the internet, the phone remote and a phone used as a Wi-Fi webcam. A second Wi-Fi
adapter (a USB one will do) keeps them.
See [Keep the internet meanwhile](#keep-the-internet-meanwhile).

## Which camera do I have?

Look at what is printed on the camera or in its booklet, or at what its app is called.

| What you have | Where to start |
| --- | --- |
| A body or action camera that makes its own Wi-Fi network, with a name such as `ZC_...`, `BodyCam...`, `SJCAM...` or `Novatek...` | [Camera hotspot](#camera-hotspot-wi-fi) |
| One whose network is called `ActionCam_...` or `Sightline_...` | Read [what this camera is like](#what-this-camera-is-like), then [Camera hotspot](#camera-hotspot-wi-fi) |
| A camera on your own router, with ONVIF or RTSP on its box | [Network camera](#network-camera--url) |
| A phone app that turns the phone into an IP camera and shows an `http://` address | [Network camera](#network-camera--url) |
| A phone you can link to the computer | [A phone as the camera](phone-camera.md) is easier |
| A camera that works only with its maker's phone app | Try [Camera hotspot](#camera-hotspot-wi-fi). Many of these [cannot be used](#if-it-does-not-work) |

RTSP is the usual way for a camera to send its picture over a network. ONVIF is how such cameras answer when a program
asks which cameras are there. lumap can only use a camera that sends its picture in an open way: RTSP, or pictures over
HTTP. The name on a camera does not promise that. The picture lumap shows you before you add it does.

## Camera hotspot (Wi-Fi)

For a camera that makes its own Wi-Fi network. lumap can look for the network and join it on Windows. On a Mac or on
Linux, join it yourself and go on with [Network camera / URL](#network-camera--url). The camera's address is usually the
one your computer calls the router of that network. An `ActionCam_...` camera has `192.168.100.1`.

1. Switch the camera on, and its Wi-Fi too.
2. In Rig, open **Wi-Fi cameras**, further down on the Camera card (the Calibration Studio has it too). Stay on
   **Camera hotspot (Wi-Fi)**.
3. Press **Scan nearby Wi-Fi**. Look for your camera under **Likely cameras**. If it is not there, open
   **Other nearby Wi-Fi** and type part of its name in **Filter Wi-Fi**.
4. With two Wi-Fi adapters, check that **Wi-Fi adapter** names the spare one.
5. Press the join button beside the camera's name. If joining cuts something off, lumap says what, and asks. If it asks
   for the **Wi-Fi password**, type the one printed on the camera, or press **Use 12345678** for the one many cameras
   come with. Leave it empty if Windows knows the network already. Then press **Connect**.
6. Wait a few seconds. lumap looks for the camera's picture by itself.
7. Check the picture. Type a **Camera name**, choose its **Role** ([what each is for](several-cameras.md#what-each-camera-is-for))
   and press **Add Wi-Fi camera**.

**Already on the camera's Wi-Fi?** A green box says "Connected to" and the camera's name. Press
**Detect & connect stream** and go on with step 7. If there is no such box, press **Scan nearby Wi-Fi** first.

**You should see:** a green box with one picture from the camera, then the camera in the list on the Camera card. An
`ActionCam_...` camera shows no picture here, because it has only one to give. Another camera's box can lack one too,
when the picture did not come in time.

Nothing joins a network until you press the button. When joining would cut something off, lumap says so first, and
**Cancel** or **Keep my connection** leaves everything as it is. Joining is off while a show is live or a projector
window is open.

**The Wi-Fi password.** lumap writes it into no show, settings file or log. It hands it to Windows, and Windows keeps
it for your Windows account once the join succeeds, as for any network you join. If lumap added a new profile for a
join that failed, lumap deletes that profile again. A profile that was already in Windows is never deleted. Whoever
uses your Windows account may be able to look up a saved password. To take it back, open the list of known Wi-Fi
networks in the Windows settings and forget the camera's network.

### Keep the internet meanwhile

- **A second Wi-Fi adapter.** One stays on your network, the other joins the camera.
- **A phone on a cable.** Share the phone's internet with the computer, which the phone calls **USB tethering**. The
  computer's own Wi-Fi is then free for the camera. Disconnect it from your own network in Windows first: while the only
  adapter is on that network, lumap shows no join button.

Windows goes back to a network it joins automatically whenever it likes, which can interrupt the camera. Turn off
*Connect automatically* for your own network while you use the camera.

## Network camera / URL

For a camera or a phone app on the same network as this computer.

1. In Rig, open **Wi-Fi cameras**, further down on the Camera card, and choose **Network camera / URL**.
2. Press **Find cameras on this network**, and **Use this** on yours. If it is not found, type its address in
   **Stream URL**: `rtsp://...`, `http://...`, or only the number, such as `192.168.1.50`.
3. If the camera has a login, type its **Username** and **Password**.
4. Press **Test stream**. For an address that is only a number, press **Auto-probe IP**: lumap tries the usual places and
   fills in the rest.
5. Type a **Camera name**, choose its **Role** and press **Add camera**.

Leave **Protocol** on **Auto**. Choose a **Wi-Fi adapter** only when the camera is on another adapter than your own
network.

**You should see:** a green box, as a rule with one picture from the camera, then the camera in the list on the Camera
card.

To change it later, press **Edit / Re-test** on the camera's row, then **Re-test stream** and **Save changes**.

**Note:** Many Wi-Fi body and network cameras switch on infrared LEDs in the dark, and lumap marks them with a **Night vision** badge. That helps in a dark room, though if the camera's night light washes out the stripes during a scan, turn night vision off on the camera for the scan and back on afterwards.

## If it does not work

| lumap says | What it means | What to do |
| --- | --- | --- |
| "No known camera network name in range" | No network has a name lumap knows | Open **Other nearby Wi-Fi**. Check that the camera's Wi-Fi is on: some switch it off by themselves |
| "This computer's only Wi-Fi adapter ... is on ..." and there is no join button | Joining would cut off your own network, so lumap does not do it for you | Plug in a second Wi-Fi adapter. Or join the camera in Windows yourself, then press **Scan nearby Wi-Fi** and **Detect & connect stream** |
| "No spare Wi-Fi adapter is available" | Every Wi-Fi adapter belongs to a camera on the show's list already, perhaps to this one, or this computer has none | Join the camera in Windows yourself, or plug in another adapter |
| "Needs the Wi-Fi password printed on the camera" | Most often, Windows has no password for this network. The words in brackets give its answer | Type it, or press **Use 12345678**, then **Connect** |
| "authentication failed or timed out" | Windows did not take the password, or the camera did not answer in time | Type it again, close to the camera. A Wi-Fi password has at least 8 characters. If the camera's network is marked "WPA3", join it in Windows yourself |
| "Windows did not join ..." | lumap waited up to about 15 seconds for Windows to connect to the camera's network and get an address, and it did not | Check the password and that the camera is close enough, then press **Connect** again. Nothing is probed until Windows has joined |
| "Connected ... to ...", and then "Camera didn't expose a standard stream" | Windows joined the network and got an address, but nothing at that address answered as a standard camera stream | Look in Windows which network it is on and check the camera's address. On another or none: press the join button again and type the password, even if Windows knows the network |
| "all common camera ports" | Nothing answered as a camera at that address, whatever else the line says | Check that this computer is on the camera's network and that the address is right |
| "asked for a username and password" | The camera has a login of its own | Make sure that this computer is on the camera's network, so that the password does not go to another device. Press **Enter custom RTSP/HTTP URL manually** when lumap offers it. Under **Network camera / URL**, type the name and password and press **Test stream** |
| "port 8899 open" | The camera probably speaks only to its maker's app | See below |
| "no standard RTSP, MJPEG, or JPEG snapshot stream was found" | Something answers, but not with a picture lumap can read | Look in the camera's booklet for its stream address. Press **Enter custom RTSP/HTTP URL manually** and type it. If there is none, see below |
| "No ONVIF cameras answered" | No camera on this network answers to ONVIF. Some have it switched off | Switch it on in the camera's own app, or type the address |
| "Windows-only" | lumap cannot join networks on this computer | Join the camera's network yourself, then type the camera's address under **Network camera / URL** |

**A camera that works only with its own app.** Plug it in with a cable: some cameras can be a webcam then, often called
PC camera mode. If yours cannot, use [a phone](phone-camera.md) or another camera. **Copy probe report** copies what
lumap found, for somebody who helps you. It has the camera's address, and not the password you typed in its box.

A camera that worked before and has stopped: see
[What the camera card says](camera.md#what-the-camera-card-says).

<details>
<summary>How it works</summary>

- lumap tries a camera for four seconds at most. It looks at the usual ports, wakes Viidure and Novatek cameras, and
  tries the usual RTSP, MJPEG and JPEG addresses. If the camera's address is not the one lumap took, type it in
  **Camera gateway IP** and press **Probe camera**.
- **Find cameras on this network** only follows addresses on the networks this computer is on, asks at most 16 cameras
  for their stream within about five seconds, and never sends a password.
- To join a network with a password, lumap hands Windows a small file that holds it as plain text, in your temporary
  folder, and deletes the file when Windows has answered. If lumap or the computer stops in that moment, the file can
  stay there.
- **Protocol** can also be **RTSP**, **HTTP MJPEG**, **JPEG Snapshot**, **Novatek RTSP**, **Viidure RTSP** or
  **Generalplus ActionCam**.
- lumap sends a camera's password only to the camera's own address. A wake-up address in a show file that points at
  another computer is called without it. An address written in a way two programs could read as two different computers
  (a `#` or a second `@` before the path, a backslash or a space in the address, or an IP address written as one long
  number) is refused. lumap's own picture readers do not follow a camera that sends them on to another address.
- Both `http://` and `https://` streams decoded by `ffmpeg` with a password go through a small loopback proxy on
  `127.0.0.1` with a random per-stream token, so the password stays off `ffmpeg`'s command line and redirects are not
  followed. For `https://`, the proxy also checks the camera's certificate against the remembered fingerprint for that
  session scope. An RTSP
  stream (`rtsp://` or `rtsps://`) is decoded by `ffmpeg`, which is given the password in the address because `ffmpeg`
  lacks a header option for RTSP credentials. Before that, lumap asks an `rtsp://` camera without the password whether
  it sends callers on to another address, and does not open one that does. A camera that only does so after it has the
  password, and an `rtsps://` one, is not caught by this.

</details>

## The password of a network camera

This is the login of the camera itself, not of its Wi-Fi. Type it once and tick
**Remember it on this computer**. The camera then opens by itself the next time lumap starts, in a
room that starts with the computer too. The tick is off at first, because the computer may not be
only yours. Without it, lumap has the password until it closes.

- **Where it is kept:** in the computer's own password store: Credential Manager on Windows, the
  Keychain on a Mac, the Secret Service on Linux. It is never in the show, a settings file, a log
  or the phone remote. `this-computer.toml` in the settings folder lists only the addresses that
  have one. The camera's address and the username are in the show.
- **Type it in its own box, not in the address.** lumap takes a password out of an address before
  saving when it recognises it: before the `@`, in common query names (`password`, `passwd`, `pwd`,
  `pass`, `pw`, `p`, `loginpas`, `userpassword`, `passcode`, `token`, `apikey`, `api_key`, `key`,
  `secret`, `auth`, `pin`), and in path segments such as `/user=...&password=...` or
  `/path;password=...`. It puts the password back from memory or the password store when opening the
  camera. If an address still looks as if it holds a login elsewhere, the form warns that the
  address is saved in the show.
- **Where it is sent:** to the one address it was typed for (`rtsp` or `http`, the computer and
  the port), and only after somebody here
  [said yes to that address](camera.md#a-camera-at-an-address-waits-for-your-yes). Cameras at the
  same address, such as those of one recorder, share it.
- **When the camera refuses it:** lumap sends it once and stops, because many cameras lock after a
  few wrong ones. The camera's row says *needs its password* and has the boxes to type it again,
  with **Use this password**. **Try it again** sends the same one once more, for a camera that was
  only starting. Both work during a show.
- **When the store does not take it or does not answer:** lumap waits at most 2 seconds for the
  password store. If the store does not answer, lumap says *"The password store did not answer"* and
  keeps the camera card usable; a password typed for this session works until lumap closes.
- **Redirects:** lumap does not follow a redirect to another address (including after login on
  lumap's own HTTP reader and on its local `http://` proxy for `ffmpeg`). It stops and says *"The
  camera sent lumap to another address, so the password was not sent."* with a **Show the address**
  control so you can inspect where the camera pointed before changing anything.
- **Remembered camera identity (certificates):** home cameras commonly use self-signed HTTPS
  certificates, so checking every camera against a public certificate authority would break most
  of them. lumap remembers the SHA-256 fingerprint of the certificate first seen for each camera
  address (`scheme://host:port`) and warns when it changes (*"This camera now shows a different
  identity than before. If you did not change it, do not go on."*, with **Use it anyway** and
  **Stop**). `https://` streams with credentials decoded by `ffmpeg` check certificates through
  the loopback TLS proxy; `rtsps://` streams decoded directly by `ffmpeg` do not yet capture
  certificates, and neither loopback proxy has been verified on real camera hardware yet.
- **To take it back:** press **Forget password** on the camera's row. Taking a camera off the list
  keeps its password, so that undo brings back a camera that works; the addresses still
  remembered are under the list of cameras, each with **Forget password**. Undo never brings back
  a forgotten password. During a show, forgetting waits until the show is over. A picture that
  runs goes on until the camera is opened again.
- **What it does not do:** an address is only an address. On another network, another device may
  answer at it, and an `http://` camera is told the password unencrypted. While an `rtsp://` or
  `rtsps://` picture runs (or an `rtsp://` one is tested), other programs you run can read it while
  the camera is on, because `ffmpeg` takes the password on its command line. Plain `http://` and
  `https://` streams decoded by `ffmpeg` use a local loopback proxy so the password stays off
  `ffmpeg`'s command line (verified with a fake spawner and loopback proxy; not yet tested on real
  camera hardware).

## Action cameras over Wi-Fi

A Generalplus / Sightline action camera (`ActionCam_*`, `Sightline_*`) makes its own Wi-Fi network and answers at `192.168.100.1`. Because two such cameras answer at the same address, connect them on separate Wi-Fi adapters; lumap binds each stream to its `adapter` (`adapter` in the show file). If both cameras give their adapters the exact same IPv4 address and gateway, lumap tells you so instead of showing the wrong camera: disconnect one adapter and connect it again, or give it an address of its own in Windows.

### What this camera is like

The notes below apply **only** to legacy Generalplus / Sightline action cameras (`ActionCam_*` / `Sightline_*`, firmware `20240708 V1.3`) -- standard RTSP, HTTP MJPEG, ONVIF, and bodycam streams do **not** need battery restarts and reconnect by themselves when power or Wi-Fi returns:

- **One picture each time it is switched on.** A Generalplus action camera's card says so, and the first **Look through it** asks *Use this camera's one picture now?* before anything is sent (**Use it now** or **Not now**). It gives its live picture to the first connection that asks after it starts, and to no other. lumap opens it once, shares it between everything that watches (the card, a scan, a recording) and never closes it, not even when nothing watches.
- While lumap asks the camera for its picture, which takes a few seconds, the card says so. Nothing offers to ask it again, and a check of its address waits.
- When the picture ends, the card shows *needs restarting* and says what to do: take the camera's battery out, put it back, switch it on and join its Wi-Fi again.
- **Its Wi-Fi goes to sleep.** With nobody using it the camera switches its network off within about a minute, and Windows goes back to your own. Press the camera's Wi-Fi button and join again. While lumap shows its picture the network stays up.
- **640x360, about 12 pictures a second**, with the date burnt into the corner.

**Exposure** on a Generalplus action camera's card asks it to film up to two stops darker or brighter
(**As the camera has it** asks nothing).

*Pull 1080p SD card clip from (camera)*, on the **Recording** card in Perform, copies the newest clip off a Generalplus action camera's card beside the last take and lines it up by the sync flash.

When a Generalplus camera does not start, the card says why under **Look through it**: *out of reach* when this
computer is not on its Wi-Fi or the camera has switched that off, or *used by another app* (close the camera's own
phone app). For all other Wi-Fi cameras, check that the camera is powered on and on the same network, or use
**Edit / Re-test** on its row.
