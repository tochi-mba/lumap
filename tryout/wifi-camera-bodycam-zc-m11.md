---
id: wifi-camera-bodycam-zc-m11
title: Test Wi-Fi body camera (ZC_M11), LAN RTSP/MJPEG stream URLs, and legacy ActionCam_ regression
status: untested
priority: 1
area: camera
gear: [webcam, phone]
session: camera-and-scan
todos: [wifi-camera-discovery-and-any-ssid-join, wifi-camera-universal-rtsp-mjpeg-backend, wifi-camera-auto-probe-and-lan-discovery, wifi-camera-ui-rename-and-guided-setup, docs-wifi-cameras-guide-and-terms]
added: 2026-12-18
last_tested: ""
---

## Setup

- Power on the Wi-Fi body camera (`ZC_M11_10651999fd36` or another Wi-Fi body/action cam) and turn on its Wi-Fi mode so the SSID + `WPA2: 12345678` screen is visible.
- Ideally plug in a second USB Wi-Fi adapter so your main Wi-Fi adapter stays on your home router (keeping phone remote + internet alive), OR test single-adapter joining while no projector windows are open.
- Optional: also have an Android phone running **IP Webcam** or an RTSP/ONVIF camera on your LAN to verify **Network camera / URL** mode.

## Steps to try

1. Open lumap **Rig -> Camera -> Wi-Fi cameras (Rig)** and click **Scan nearby Wi-Fi**.
2. Confirm `ZC_M11_10651999fd36` appears under **Likely cameras** with a **Body / Action cam** badge and signal percentage (and other router SSIDs remain reachable under **Other nearby Wi-Fi**).
3. Click **Join ZC_M11_10651999fd36**, tap the **Use 12345678** chip (or type the WPA2 password shown on the camera), accept any adapter confirmation if shown, and wait for the gateway & auto-probe step.
4. Inspect the probe result: either click **Add Wi-Fi camera** if a live 1-frame preview appears, OR press **Copy probe report** if that firmware uses a locked proprietary protocol.
5. Switch to the **Network camera / URL** tab, run **Find cameras on this network** (ONVIF) or enter a direct `rtsp://` / `http://` MJPEG URL (e.g. phone IP Webcam `http://<phone-ip>:8080/video`), click **Test stream**, and add it as a camera slot.
6. Confirm **Look through it**, **Rotate left/right**, **Mirror**, and **Remove** work on the new `Wi-Fi camera` slot, and check there is NO false `"take its battery out"` warning on a standard RTSP/HTTP camera.
7. Regression check (when you also have the `ActionCam_*` camera handy): verify `ActionCam_*` still shows the Generalplus keep-alive/exposure UI and connects normally.

## What good looks like

- `ZC_M11_*` shows up immediately without hiding non-`ActionCam_` SSIDs, joins cleanly using the WPA2 password (with adapter safety warning honored), and never hardcodes `192.168.100.1`.
- If the bodycam speaks standard RTSP/HTTP/Viidure/Novatek, lumap detects the stream, shows a crisp 1-frame preview, and streams continuously in **Look through** and scans.
- If the bodycam firmware locks video to a proprietary mobile-app UDP protocol, lumap clearly reports which ports answered (**Copy probe report** copies the report) instead of timing out silently on `192.168.100.1`.
- LAN RTSP / HTTP MJPEG URLs stream smoothly with low latency, reconnect after temporary dropouts, and never leak passwords into `.lumap.toml` or logs.

## Edge cases to poke

- Enter a wrong Wi-Fi password on purpose and verify lumap shows a clear password error and stays ready to retry without leaving a stale broken state.
- Add a second USB Wi-Fi adapter and verify joining `ZC_M11_*` on the spare adapter keeps internet and Phone Remote connected on the main adapter.
- Enter a camera URL that requires Basic/Digest auth (`401`): verify lumap asks for Username/Password cleanly and scrubs the password from error text, slot badges, and `.lumap.toml`.
- Try opening a **Projector window** or **Show mode** and verify Wi-Fi switching stays disabled so a live show's network cannot accidentally drop.
