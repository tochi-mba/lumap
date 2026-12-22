---
id: wifi-camera-join-waits-for-windows
title: Joining a camera's Wi-Fi waits until Windows has really joined
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/actioncam_wifi.rs, crates/lumap-app/src/editor/panels/steps/camera_wifi.rs]
depends: []
added: 2026-12-22
---
Read in the code on 2026-12-22 while checking the Wi-Fi camera guide; nothing was run, and the answer of a real Windows was not seen.

**What is wrong.** `add_temp_profile_and_connect` and `join_network_with_password` in `crates/lumap-sources/src/live_input/actioncam_wifi.rs` (lines 867-879 and 904-912) return `Connected ... to ...` as soon as `netsh wlan connect` ends without an error. Windows is known to answer that command when it has taken the request, before it has joined and before the camera has checked the password. `WifiUi::join` in `crates/lumap-app/src/editor/panels/steps/camera_wifi.rs` (lines 377-403) then lists the adapters once, straight away, and `handle_join_outcome` (lines 272-305) clears the password, closes the box and starts looking for the camera.

**What a person meets.** With a wrong password: a green `Connected`, then `Camera didn't expose a standard stream`, and never that the password was wrong. With the right one on a slow camera: the same. The adapter can still have its old address, or none, so what lumap asks for a picture can be the person's own router; the advice can then say that the camera asked for a username and password. The wrong password also stays in the Windows network profile, because the profile is added before the connect and nothing takes it back.

**Done looks like.**
- After the connect, lumap asks `netsh wlan show interfaces` until the adapter is connected to that network and has an address, for a stated time (about 15 s). Meanwhile the box says that it is joining. All of it runs on the join thread, never on a frame.
- Only then does it say `Connected` and look for the camera, from the adapter's new address.
- When the time is up, the box stays open with the password in it and says: `Windows did not join <network>. The password may be wrong, or the camera is too far away.` Nothing is asked for a picture.
- A profile that lumap added for a join that failed is taken away again. One that was there before is never deleted.

**How it is proved.** The waiting is a function that is given the way to list adapters and the clock, tested on Linux with literal netsh text: joined at once, joined after three asks, never joined, joined to another network, joined without an address. A UI test in `wifi_camera_tests.rs` with a join that fails late: the box is open, the password is still there, no probe ran. The real calls need a real Windows machine with Wi-Fi and a camera or a phone hotspot: right password, wrong password, network switched off. That part is a try-out card, not a claim.

**UI/UX.** No new control. The words above.

Secrets: a reviewer who did not write it reads the change. No password in a message, a log or a test's output. `helpers-back-off-and-hide` owns the temporary file that holds the password; `code-old-wifi-joins-go` removes the unused joins beside this one.

## Docs & ADRs to update

- `docs/rig/action-camera.md`: the row `Connected ... to ...` under "If it does not work", and "The Wi-Fi password".
- `docs/reference/troubleshooting.md`: point 6 of the Wi-Fi camera entry.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` (under 0.16.1).
- A try-out card in `tryout/`.
- ADR: none expected; `docs/adr/0002-wifi-camera-ui-rename-and-guided-setup.md` has the decision.
