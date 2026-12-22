# docs-wifi-cameras-guide-and-terms: written, not built or run

Written 2026-12-22 as Markdown and `docs/terms.json` only. No cargo command was run. The Wi-Fi camera screens are built
(the to-do's "once it lands" is over), so the guide says what they do now. No sentence waits for the rename.

## Files changed

- `docs/rig/action-camera.md`: a table "Which camera do I have?", steps for each of the two ways, a table of what lumap
  says when it fails, and folds for the rest. The password section and the action camera section are the old text, but
  for one sentence and a paragraph on USB tethering that moved up. The old headings, and so their links, are kept.
- `docs/rig/several-cameras.md`: step 2 of "Adding a camera", and two lines under "If it goes wrong".
- `docs/reference/troubleshooting.md`: the Wi-Fi camera entry only.
- `docs/terms.json`: new terms RTSP and ONVIF; "Wi-Fi camera" and "action camera" say it more plainly.
- `docs/multi-camera.md`: the old page's links have the page's name of today.
- `CHANGELOG.md`: one line under Changed.

What was wrong before:

| The page said | The code does |
| --- | --- |
| lumap warns before a join that cuts off the internet | With one adapter on your own network it offers no join button at all (`actioncam_wifi.rs` 479-496, `camera_wifi_hotspot.rs` 387) |
| Wi-Fi passwords are never saved | lumap saves none, but Windows keeps the network and its password: `netsh wlan add profile ... user=current` (`actioncam_wifi.rs` 848-856), and nothing deletes the profile |
| Nothing about other systems | Looking for networks and joining them are Windows only (`actioncam_wifi.rs` 778, 803, 925) |
| Add a camera: open the probe setup, then **Save camera** | The setup adds the camera itself; **Save camera** stays grey without an address (`camera_slots.rs` 681-688) |

Where the labels and messages are, under `crates/lumap-app/src/editor/panels/steps/`:

- `camera_wifi.rs`: section and tabs 537-561; joining refused during a show or with a projector window 492-499; password
  asked for 299-306.
- `camera_wifi_hotspot.rs`: green box 124-170; **Scan nearby Wi-Fi** 69; **Likely cameras** 239-247; **Other nearby Wi-Fi**
  and **Filter Wi-Fi** 265-274; **Wi-Fi adapter** 323; **Keep my connection** 460; **Wi-Fi password** 473;
  **Use 12345678** 495; **Connect** 507; **Camera gateway IP** and **Probe camera** 557-567; name, role and
  **Add Wi-Fi camera** 631-646; failure card 684-752.
- `camera_wifi_netcam.rs`: finding cameras 48-95; **Use this** 111; the form 158-297; failure card 424-462.
- `camera_slots_wifi.rs`: **Edit / Re-test** 312; **Re-test stream** 413; **Save changes** 425.
- In `crates/lumap-sources/src/live_input/`: names lumap knows, `actioncam_wifi_profile.rs` 91-124; join errors 311-370;
  the probe's advice, `camera/netcam_probe_report.rs` 402-545; four seconds, `camera/netcam_probe.rs` 192; an action
  camera's probe has no picture, `netcam_probe_report.rs` 86-93.

## Tests written

None: words only. The lead runs, in this order:

1. Delete two lines of `docs/ordinary-names.txt`: 941 `Join (network)` (on no page and no screen now) and 2491 `RTSP`
   (a term now). Until then `cargo xtask check-site-docs` should fail on exactly these two, and on stale pages.
2. `cargo xtask docs` (also rewrites `docs/reference/glossary.md`), and commit what it makes.
3. `cargo xtask check-site-docs`: should pass.
4. `cargo xtask check-docs`: should pass, with every label found.
5. `cargo xtask check-em-dashes` and `cargo xtask site`.

A script outside the repository that copies the rules for labels, names, links and terms was run on the result. It is
not the gates.

## To check by hand in the app

- Both sets of steps in `action-camera.md`, and "Adding a camera" in `several-cameras.md`.
- On the website: the two tables on a phone.

## To check on the real rig

- On Windows: join a camera with a wrong password. See "Least sure of".
- A `ZC_` body camera, an `ActionCam_` camera and an IP camera, each by its steps.
- After joining, Windows lists the camera's network among its known networks.

## Least sure of

- "Connected" and then no camera: the code asks `netsh wlan connect` and believes its answer, and reads the adapter's
  address straight after. That Windows answers before it has joined, and before a password is checked, is general
  knowledge, not tried here. If so, it is a fault in the app: lumap should wait for the network and say that the
  password was wrong. No code was changed and no to-do added.
- That a computer on a cable, or with a phone's internet by cable, keeps the internet: how networks work, not lumap.
- That some cameras switch off their Wi-Fi or ONVIF by themselves, and "PC camera mode": general knowledge.
- WPA3: lumap writes a WPA2 profile only (`actioncam_wifi_profile.rs` 219), so a network with WPA3 alone should fail.
- The firmware number, one minute until the Wi-Fi sleeps and 12 pictures a second are the old page's.

## Left on the to-do

- The two lines of `docs/ordinary-names.txt`, `cargo xtask docs` and the gates.
- The page is over 1,200 words. The password section could be a page of its own; its heading is linked from
  `camera.md` and `troubleshooting.md`.
- No picture of the Wi-Fi camera screens: waits for `docs-screenshots-five-workspaces`.
- No ADR was written: `docs/adr/0002-wifi-camera-ui-rename-and-guided-setup.md` has the decision.

## Second reading

Read 2026-12-22 by an agent that did not write it. No cargo command was run and nothing was tried on Windows, a Mac or a
camera. `todo.py check` and `check_site.py` pass.

**Checked.** Paths are under `crates/lumap-sources/src/live_input/` (L) and
`crates/lumap-app/src/editor/panels/steps/` (S).

- The Wi-Fi password: L `actioncam_wifi_profile.rs` 238-273 writes it as plain text into a file in the temporary folder,
  deleted on drop, which is after both `netsh` calls (L `actioncam_wifi.rs` 837-880), so not "right after". The profile
  is added for this Windows user (855) before the connect, so it can stay after a join that failed. Nothing deletes it.
  Nothing logs the password.
- "No join button with the only adapter on your own network": true. `actioncam_wifi.rs` 438-497 gives no adapter, S
  `camera_wifi_hotspot.rs` 304-306 and 385-387 then draw no button. With that adapter off the network the button comes.
- Windows only: `actioncam_wifi.rs` 690, 781, 806, 929. On a Mac or Linux the **Network camera / URL** way has no such
  limit in the code: the probe uses plain sockets. An `ActionCam_` camera is found there too (`netcam_probe.rs` 499-522).
- "Connected": `actioncam_wifi.rs` 867-879 and 904-912 believe `netsh wlan connect`; S `camera_wifi.rs` 377-403 lists the
  adapters once, straight after. That Windows answers before it has joined is general knowledge, not in the code.
- A network camera's login: the address and the username are in the show (`camera_slot.rs` 160-176); the password is in
  memory (L `camera/netcam_creds.rs`) or the computer's password store (`lumap-control` `platform`, `save_secret`); on ffmpeg's
  command line for RTSP and `https://`, and also while an RTSP camera is tested (`camera/netcam_probe_rtsp.rs` 441-470).
  An address keeps a password that is not before the `@` or in a known query part (`camera_slot.rs` 217-262).
- Labels and messages: S `camera_wifi_hotspot.rs`, `camera_wifi_netcam.rs`, `camera_slots_wifi.rs` 281-425,
  `camera_password.rs` 24-31, `camera_slots.rs` 566-737; L `camera/netcam_probe_report.rs` 402-545. All are there.
- WPA3: only a WPA2 profile is written (`actioncam_wifi_profile.rs` 219).
- `docs/terms.json` parses, both anchors exist, no spelling stands twice. `docs/ordinary-names.txt` is unchanged.
- The gate's rules (`site_docs/names.rs`, `terms.rs`, `links.rs`, `docs_labels.rs`), copied into a script and run on the
  base and on this: the only new findings are `Join (network)` and `RTSP` in `docs/ordinary-names.txt`, lines 941 and
  2491. The rule for those is in `site_docs/names.rs` (`problems`), not in `docs_labels.rs`. No long dash.

**Fixed.** The Wi-Fi password paragraph and the temporary file; where a password in an address ends up; ffmpeg while a
camera is tested; what the probe report holds; the "Connected" row, with a warning that the answer can be the own
router's; rows for "No spare Wi-Fi adapter is available" and "all common camera ports"; the join button comes back when
the adapter leaves the own network; step 4 (the line under the adapter speaks of lumap's choice, not of yours; the
cut-off is said after the press); a green box can lack a picture; the address to type on a Mac or Linux; "an action
camera has no such button" is true of `ActionCam_` cameras only. Two to-dos added: `wifi-camera-join-waits-for-windows`
and `camera-password-inside-its-address`.

**Not decided.** The path to known Wi-Fi networks in the Windows settings, that the address is the router's, eight
characters, PC camera mode, and cameras that switch off Wi-Fi or ONVIF: general knowledge, worded as advice. The page
has about 2,900 words, not 1,200 as said above; `docs/STYLE.md` says to split it.

**Verdict:** ready for the lane.
