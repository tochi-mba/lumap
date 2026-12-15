---
updated: 2026-12-15
related: [several-cameras.md, camera.md]
---
# An action camera over Wi-Fi

Use an action camera that makes its own Wi-Fi network.

## Action cameras over Wi-Fi

An action camera makes its own Wi-Fi network and answers at `192.168.100.1`. Joining it
changes this computer's connection, so lumap never joins by itself. *Action camera Wi-Fi* (on
the Camera card, and in the Calibration Studio) lists this computer's Wi-Fi adapters and the
action cameras in range, and says which adapter to use:

- with a spare adapter, *Join (network)* joins on it straight away;
- when the only free adapter carries the internet, the first click says in plain words what
  joining cuts off, and nothing is joined until *Yes, join (network)*;
- with one adapter, which also carries the phone remote or a Wi-Fi webcam, no join is offered:
  plug in a second (USB) Wi-Fi adapter, or join by hand.

Joining is never offered while the show is live or a projector window is open. Once joined,
*Add (network) as a camera* adds it as an extra camera. Two action cameras need two adapters,
because both answer at the same address. An adapter that is on the camera's network already
(joined in Windows, say) is shown as *joined*, with the same *Add (network) as a camera*, and
what is out of reach meanwhile.

### What this camera is like

lumap speaks to the camera as it was measured (`ActionCam_*`, firmware 20240708 V1.3), and
three of its habits are worth knowing before a show depends on it:

- **One picture each time it is switched on.** The camera gives its live picture to the first
  connection that asks after it starts, and to no other. lumap opens it once, shares it between
  everything that watches (the card, a scan, a recording) and never closes it, not even when
  nothing watches. If the picture does end (the camera's Wi-Fi was left, lumap was closed, the
  camera hung up), the card says so: take the camera's battery out, put it back, switch it on
  and join its Wi-Fi again. Until then its own buttons stay stuck too. lumap does not keep
  asking a camera in that state; it asks again by itself once the camera has been away and
  come back.
- **Its Wi-Fi goes to sleep.** With nobody using it the camera switches its network off within
  about a minute, and Windows goes back to your own. Press the camera's Wi-Fi button and join
  again. While lumap shows its picture the network stays up.
- **640x360, about 12 pictures a second**, with the date burnt into the corner.

When the camera does not start, the card says why under *Look through (camera)*: not on its
Wi-Fi, held by another app (it answers one at a time: close the camera's own phone app), or
which step it refused.
