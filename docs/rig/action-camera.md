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
because both answer at the same address; lumap reaches each through the adapter it was on when
it was added (`adapter` in the show file, the adapter's name or its address). If both cameras gave
their adapters the same address, lumap says so instead of showing the wrong one: disconnect one
adapter and connect it again, or give it an address of its own in Windows. An adapter that is on the camera's network already
(joined in Windows, say) is shown as *joined*, with the same *Add (network) as a camera*, and
what is out of reach meanwhile.

### What this camera is like

lumap speaks to the camera as it was measured (`ActionCam_*`, firmware 20240708 V1.3), and
three of its habits are worth knowing before a show depends on it:

- **One picture each time it is switched on.** The camera's card says so, and the first
  *Look through it* asks *Use this camera's one picture now?* before anything is sent (*Use it
  now* or *Not now*). The camera gives its live picture to the first
  connection that asks after it starts, and to no other. lumap opens it once, shares it between
  everything that watches (the card, a scan, a recording) and never closes it, not even when
  nothing watches. If the picture does end (the camera's Wi-Fi was left, lumap was closed, the
  camera hung up), the card shows *needs restarting* and says what to do: take the camera's battery out, put it back, switch it on
  and join its Wi-Fi again. Until then its own buttons stay stuck too. lumap does not keep
  asking a camera in that state; it asks again by itself once the camera has been away and
  come back.
- **Its Wi-Fi goes to sleep.** With nobody using it the camera switches its network off within
  about a minute, and Windows goes back to your own. Press the camera's Wi-Fi button and join
  again. While lumap shows its picture the network stays up.
- **640x360, about 12 pictures a second**, with the date burnt into the corner.

**Exposure** is how bright a camera takes its picture. This camera sets its own from the whole
picture, so a bright projection in a dark room comes out burnt white. *Exposure* on its card asks it to
film up to two stops darker or brighter; *As the camera has it* asks nothing. It is asked while its picture runs and the card
then shows what the camera says it uses. This has not been tried on a real camera yet: look
through it to see whether the live picture changes.

Want the internet on this computer while you use the camera? Connect a phone with a cable and share
its internet with the computer, which the phone calls **USB tethering**. The computer's own Wi-Fi is then
free for the camera.

Windows goes back to a network it joins automatically whenever it likes, which ends the picture:
turn off *Connect automatically* for your own network while you use the camera.

*Pull 1080p SD card clip from (camera)*, on the **Recording** card in Perform, copies the newest clip off the
camera's own card beside the last take and lines it up by the sync flash. Reading the card ends
the live picture, which then needs the battery out and in, so pull it when you are done filming.
This has only been tested against a stand-in for the camera, not a real one.

When the camera does not start, the card says why under *Look through it*: *out of reach*
when this computer is not on its Wi-Fi or the camera has switched that off, held by another app
(it answers one at a time: close the camera's own phone app), or which step it refused.
