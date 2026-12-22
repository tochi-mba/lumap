---
updated: 2026-12-22
related: [several-cameras.md, camera.md]
---
# Wi-Fi cameras

Connect Wi-Fi body cameras, action cameras, RTSP/ONVIF IP cameras, and phone IP camera apps.

Open **Wi-Fi cameras** on Rig's Camera card or in the Calibration Studio. It has two tabs:
- **Camera hotspot (Wi-Fi)** for cameras that broadcast their own Wi-Fi network (`ZC_M11_*`, `ActionCam_*`, `SJCAM_*`, `Novatek_*`, or any other SSID in range).
- **Network camera / URL** for ONVIF IP cameras on your router/LAN, phone IP webcam apps, or direct `rtsp://` and `http://` stream URLs.

## Camera hotspot (Wi-Fi)

- **Already connected in Windows:** If a Wi-Fi adapter is already on a camera hotspot (such as `ZC_M11_0123456789ab` on gateway `192.168.169.1`), a green banner offers **Detect & connect stream** to probe the camera right away.
- **Scan nearby Wi-Fi:** Lists **Likely cameras** first (with signal strength and a category badge) and puts everything else in a collapsible **Other nearby Wi-Fi** list with a **Filter Wi-Fi** box so obscure camera names are easy to find.
- **Wi-Fi adapter safety:** With a spare adapter, lumap uses it cleanly; if joining would disconnect internet or another camera, lumap warns you first. When two or more Wi-Fi adapters exist, pick which one to use from **Wi-Fi adapter**. Joining is never offered while a show is live or a projector window is open.
- **WPA2 password drawer:** Clicking **Join (network)** opens an inline password box with **Show**/**Hide**, a 1-click **Use 12345678** button for common white-label cameras, **Connect**, and **Cancel**. If joining without a password fails, the drawer stays open so you can enter the password printed on the camera. Passwords are never saved to `.lumap.toml` or logs.
- **Automatic gateway probe & 1-frame preview:** After joining, lumap reads the adapter's gateway IP (editable if your camera uses another address) and probes RTSP, Viidure/Novatek CGI wakeups, HTTP MJPEG, JPEG snapshots, and Generalplus endpoints. On success it shows a 1-frame preview, protocol badge, editable **Camera name**, **Role** picker (including *Main*), and **Add Wi-Fi camera**.
- **When no standard stream answers:** Some budget cameras use a proprietary encrypted mobile-app protocol (for example port `8899`). lumap shows a **Camera didn't expose a standard stream** card listing open ports, **Copy probe report**, **Enter custom RTSP/HTTP URL manually**, and USB PC-Cam / **Use my phone** tips.

## Network camera / URL

- **Find cameras on this network:** Runs ONVIF discovery on your LAN and lists cameras with **Use this** and **Test** buttons. It only follows addresses on the networks this computer is on, asks at most 16 cameras for their stream within about five seconds, and never sends a password.
- **Manual URL & credentials:** Enter a **Stream URL** (`rtsp://...` or `http://...`), choose a **Protocol** (*Auto*, *RTSP*, *HTTP MJPEG*, *JPEG Snapshot*, *Novatek RTSP*, *Viidure RTSP*, *Generalplus ActionCam*), optional **Username** and **Password** (kept until lumap closes, or [remembered](#the-password-of-a-network-camera)), and an optional **Wi-Fi adapter** bind. lumap sends the password only to the camera's own address: a wake-up address in a show file that points at another computer is called without it, an address written in a way two programs could read as two different computers (a `#` or a second `@` before the path, a backslash or a space in the address, or an IP address written as one long number) is refused, and lumap's own picture readers do not follow a camera that sends them on to another address. An `https://` or RTSP stream is decoded by ffmpeg, which is given the password in the address. Before that, lumap asks an `rtsp://` camera without the password whether it sends callers on to another address, and does not open one that does. A camera that only does so after it has the password, and an `https://` or `rtsps://` one, is not caught by this.
- Use **Auto-probe IP** or **Test stream** to verify a 1-frame preview before clicking **Add camera**.

## Cameras with night vision

A body camera or a network camera may switch to infrared in the dark. See
[When a camera sees in the dark](camera.md#when-a-camera-sees-in-the-dark) for what that changes.

## The password of a network camera

Type it once and tick **Remember it on this computer**. The camera then opens by itself the next
time lumap starts, in a room that starts with the computer too. The tick is off at first, because
the computer may not be only yours. Without it, lumap has the password until it closes.

- **Where it is kept:** in the computer's own password store: Credential Manager on Windows, the
  Keychain on a Mac, the Secret Service on Linux. It is never in the show, a settings file, a log
  or the phone remote. `this-computer.toml` in the settings folder lists only the addresses that
  have one.
- **Where it is sent:** to the one address it was typed for (`rtsp` or `http`, the computer and
  the port), and only after somebody here
  [said yes to that address](camera.md#a-camera-at-an-address-waits-for-your-yes). Cameras at the
  same address, such as those of one recorder, share it.
- **When the camera refuses it:** lumap sends it once and stops, because many cameras lock after a
  few wrong ones. The camera's row says *needs its password* and has the boxes to type it again,
  with **Use this password**. **Try it again** sends the same one once more, for a camera that was
  only starting. Both work during a show.
- **When the store does not take it:** lumap says so, and the password works until lumap closes.
- **To take it back:** press **Forget password** on the camera's row. Taking a camera off the list
  keeps its password, so that undo brings back a camera that works; the addresses still
  remembered are under the list of cameras, each with **Forget password**. Undo never brings back
  a forgotten password. During a show, forgetting waits until the show is over. A picture that
  runs goes on until the camera is opened again.
- **What it does not do:** an address is only an address. On another network, another device may
  answer at it, and an `http://` camera is told the password unencrypted. While an `rtsp://` or
  `https://` picture runs, other programs you run on this computer can read the password from
  ffmpeg's command line.

## Action cameras over Wi-Fi

A Generalplus / Sightline action camera (`ActionCam_*`, `Sightline_*`) makes its own Wi-Fi network and answers at `192.168.100.1`. Because two such cameras answer at the same address, connect them on separate Wi-Fi adapters; lumap binds each stream to its `adapter` (`adapter` in the show file). If both cameras give their adapters the exact same IPv4 address and gateway, lumap tells you so instead of showing the wrong camera: disconnect one adapter and connect it again, or give it an address of its own in Windows.

### What this camera is like

The notes below apply **only** to legacy Generalplus / Sightline action cameras (`ActionCam_*` / `Sightline_*`, firmware `20240708 V1.3`) -- standard RTSP, HTTP MJPEG, ONVIF, and bodycam streams do **not** need battery restarts and reconnect by themselves when power or Wi-Fi returns:

- **One picture each time it is switched on.** A Generalplus action camera's card says so, and the first *Look through it* asks *Use this camera's one picture now?* before anything is sent (*Use it now* or *Not now*). It gives its live picture to the first connection that asks after it starts, and to no other. lumap opens it once, shares it between everything that watches (the card, a scan, a recording) and never closes it, not even when nothing watches. While lumap is asking the camera for its picture, which takes a few seconds, the card says so, nothing offers to ask it again and a check of its address waits; lumap likewise waits for a check of its address that began first before it asks. If the picture does end, the card shows *needs restarting* and says what to do: take the camera's battery out, put it back, switch it on and join its Wi-Fi again.
- **Its Wi-Fi goes to sleep.** With nobody using it the camera switches its network off within about a minute, and Windows goes back to your own. Press the camera's Wi-Fi button and join again. While lumap shows its picture the network stays up.
- **640x360, about 12 pictures a second**, with the date burnt into the corner.

**Exposure** on a Generalplus action camera's card asks it to film up to two stops darker or brighter (*As the camera has it* asks nothing).

Want the internet on this computer while you use a hotspot camera? Connect a phone with a cable and share its internet with the computer, which the phone calls **USB tethering**. The computer's own Wi-Fi is then free for the camera.

Windows goes back to a network it joins automatically whenever it likes, which can interrupt a camera hotspot: turn off *Connect automatically* for your own network while you use the camera.

*Pull 1080p SD card clip from (camera)*, on the **Recording** card in Perform, copies the newest clip off a Generalplus action camera's card beside the last take and lines it up by the sync flash.

When a Generalplus camera does not start, the card says why under *Look through it*: *out of reach* when this computer is not on its Wi-Fi or the camera has switched that off, or *used by another app* (close the camera's own phone app). For all other Wi-Fi cameras, check that the camera is powered on and on the same network, or use **Edit / Re-test** on its row.
