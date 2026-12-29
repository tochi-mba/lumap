---
id: wifi-camera-bodycam-zc-m11
title: A Wi-Fi body camera (ZC_M11), a camera at an address with its password, and the old ActionCam
status: untested
priority: 1
area: camera
gear: [webcam, phone]
session: camera-and-scan
todos: [docs-wifi-cameras-guide-and-terms, helpers-back-off-and-hide, wifi-camera-join-waits-for-windows]
added: 2026-12-18
last_tested: ""
---

Takes about 40 minutes. Joining the camera's Wi-Fi takes this computer off your home Wi-Fi
unless you have a second Wi-Fi adapter: do it with no show running, and expect the phone
remote and the internet to drop meanwhile.

## Setup

- The Wi-Fi body camera (`ZC_M11_` and twelve letters and digits) switched on, in its Wi-Fi
  mode, so its screen shows the network's name and the password `12345678`.
- Better: a second USB Wi-Fi adapter, so the main one stays on your router.
- Optional: an Android phone running the app *IP Webcam*, or another camera on your network
  that has an `rtsp://` or `http://` address, and one that asks for a user name and password.
- No projector window open, and not live.

## Steps to try

1. Open **Rig**. On the *Camera* card open **Wi-Fi cameras** and press **Scan nearby Wi-Fi**.
   *See:* the camera under **Likely cameras** with a **Body / Action cam** badge and its signal
   in per cent; your router under *Other nearby Wi-Fi*.
2. Press **Join** with the camera's name. Press the **Use 12345678** chip (or type the password
   on the camera's screen). Say yes if it asks about the adapter. *See:* it joins, then looks
   for the camera's picture by itself.
3. Read the result. *See:* either a still picture from the camera with **Add Wi-Fi camera**, or
   a list of what answered with **Copy probe report**. Press whichever is there.
4. Open the tab **Network camera / URL**. Press **Find cameras on this network**, or type an
   address (the phone's *IP Webcam* shows one, ending `:8080/video`). Press **Test stream**.
   *See:* a still picture. Add it.
5. On the new camera's row press *Look through it*, *Rotate left*, *Rotate right*, tick
   *Mirror*. *See:* the picture turns each time.
6. Type the address of the camera that needs a password. *See:* its row says *needs its
   password*, with boxes. Type them, tick **Remember it on this computer**, press **Use this
   password**. Close lumap and open it. *See:* that camera opens by itself.
7. Press **Forget password** on its row. Close and open lumap. *See:* it asks again.
8. If you still have the old `ActionCam_` camera: join it the same way. *See:* its own
   keep-alive and exposure controls, as before.
9. Turn the room lights off so the camera switches into infrared **Night vision** (black and
   white). Wait about 10 to 15 seconds. *See:* the **Night vision** badge appears on its row with
   "Good for seeing people in the dark", and **Night vision** lets you pick **Find out by
   itself**, **On**, or **Off**. Open **Borrow a Colour** in **Design** while it is in night
   vision. *See:* the monochrome notice and **Choose another camera** button. Turn night vision
   off (or use a colour camera) before running a visible room scan if stripes wash out.

## What good looks like

- `ZC_M11_...` shows at once, other networks are not hidden, and it joins with the password.
- A camera that speaks a usual language gives a sharp still picture and then a steady stream
  in *Look through it* and in a scan.
- A camera that only talks to its own phone app says so, with which ports answered, instead of
  waiting for ever.
- No password is in the show's file (open `<show>.lumap.toml` in Notepad and search for it),
  in the status line or in the log.
- There is no *take its battery out* advice for an ordinary network camera.

## What a fail looks like, and what to note

- A spinner that never ends. The home Wi-Fi not coming back after you leave the camera's.
- A password in the show's file, in a message or in the log.
- Note: press **Copy probe report** and paste it into a file; the camera's model and firmware;
  the status line; and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A wrong Wi-Fi password on purpose: lumap waits up to about 15 seconds while saying it is
  joining, then keeps the drawer open with the password still in it and says
  `Windows did not join <network>. The password may be wrong, or the camera is too far away.`
  Nothing is probed, and `netsh wlan show profiles` does not list a new profile added only for
  that failed join (a profile that existed before is never deleted).
- Network switched off or out of range: same timeout message, drawer stays open ready to retry.
- With the second adapter: joining the camera on it keeps the internet and the phone remote
  alive on the first.
- A wrong camera password: lumap sends it once and stops (many cameras lock after a few).
  **Try it again** sends the same one once more.
- Open a projector window, or go live, and look at the Wi-Fi buttons: they are off, so a show's
  network cannot drop.
- Switch the camera off while lumap looks through it.

## Back to normal

- Join your home Wi-Fi again (Windows' Wi-Fi menu) and check the internet works. Remove the
  test cameras from the card (*Remove*). Press **Forget password** for each address listed
  under the cameras. Unplug the second adapter.

## Where this stands

- The to-dos this sheet named when it was written (`wifi-camera-discovery-and-any-ssid-join`,
  `wifi-camera-universal-rtsp-mjpeg-backend`, `wifi-camera-auto-probe-and-lan-discovery`,
  `wifi-camera-ui-rename-and-guided-setup`) are not in `todo/` now; the features are in the
  app. Open: `docs-wifi-cameras-guide-and-terms`, `helpers-back-off-and-hide`,
  `wifi-camera-join-waits-for-windows` (code and unit/UI tests landed; needs real Windows Wi-Fi
  check for right password, wrong password + profile cleanup, and network switched off).
- Steps 6 and 7 are the network-camera password, which had no sheet of its own.
