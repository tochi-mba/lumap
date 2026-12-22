---
updated: 2026-12-22
related: [widgets.md, ../ambient/notifications.md]
---
# Device status and now playing

Show batteries, the Wi-Fi and the song that is playing.

- **Device status** shows the laptop's battery, its Wi-Fi and the linked phone's battery.
  Settings: *Status style* (*Orb*, *Minimal*, *Neon*, *Retro*), *Status layout* (*By shape*, *In a
  row*, *In a stack*), *Show the laptop battery*, *Show the Wi-Fi*, *Show the phone battery*,
  *Show status labels*, *Show the network name* (off: the network's name stays off the wall),
  *Status colour of its own* with *Status colour*, and *Status brightness*. Addresses:
  `/source/<id>/style`, `layout`, `show_laptop`, `show_wifi`, `show_phone`, `show_labels`,
  `show_ssid`, `color` (`#rrggbb` or `auto`), `peak`, `wide`. Read on Windows only, every 20
  seconds while a panel is shown; nothing is sent anywhere. Other systems show each item as
  unknown.
- **Now playing** shows the track the computer is playing, a spectrum, the speaker volume and
  the track's progress. Settings: *Now playing style* (*Atelier*, *Minimal*, *Neon*, *Retro*),
  *Show album art*, *Show visualizer*, *Show volume bar*, *Show track progress*, *Now playing
  colour of its own* with *Now playing colour*, and *Now playing brightness*. Addresses:
  `/source/<id>/style`, `show_art`, `show_visualizer`, `show_volume`, `show_progress`, `color`,
  `peak`, `wide`. The track is read from Windows' media session; other systems have no reader yet.
- **Notifications banner** and **Notifications glow** put the computer's notifications on the
  wall (Windows). *Send test notification* in either inspector shows a sample. Every setting is
  described in [Notifications on the wall](../ambient/notifications.md).

## More on now playing

**Now playing.** The *Now playing* tile in Design's **Library** (*Widgets*), or *Now playing,
atelier* (or *minimal*, *neon*, *retro*) in the **Ambient content** list of the Ambient
workspace (`"content": {"kind": "now_playing", "style": "atelier"}`),
displays the active track playing on the computer (title, artist, app, album art thumbnail, and
how far it is), as Windows reports them, with a spectrum that moves with the sound and the
computer's speaker volume, under a safe
`peak` brightness cap (0.75 by default). Every setting (`style`, `show_art`, `show_visualizer`,
`show_volume`, `show_progress`, `color`, `peak`, `wide`) works live through `/source/<id>/*`
or the *Settings* button on any ambient piece row.

The bars show the bass at one end and the hats at the other while **React to any music this
computer plays** is on (**Perform**, *Music*: see [Music](../perform/music.md)) or lumap's own
songs play. With it off lumap does not listen to the sound: the bars follow only how loud
Windows says it is.

## More on device status

**Device status.** *Device status, orb* (or *minimal*, *neon*, *retro*) in a piece's content
menu, or `"content": {"kind": "device_status", "style": "neon"}`, is a live panel of the
computer's battery, its Wi-Fi and the phone's battery, each with a big number and a small
label under it. The four styles: *Orb*, a glass orb of liquid at the charge, a beacon whose
rings light with the signal, and a phone filling up; *Minimal*, clean line icons inside a
thick ring gauge; *Neon*, glowing tube outlines that flicker as they change; *Retro*,
pixel-art segments and LCD digits. Each state shows itself: charging flows and pulses up,
full glows calmly, low (under 20 %) breathes amber, critical (under 8 %) pulses red once a
second without ever flashing the whole panel, a battery just taken off the charger says
*unplugged* for a few seconds, strong, fine and weak Wi-Fi light three, two or one ring (weak
ones stutter), and offline Wi-Fi or a phone that is not linked is dim, crossed through and
slowly fading in and out. Plugging in sends a spark up into the icon; every other change has
a short ring of its own. In the inspector: *Status style*, *Status layout* (by the place's
shape, in a row or in a stack), a tick for each item, *Show status labels*, *Show the network
name* (off by default: the network's name stays off the wall), a colour of its own (amber and
red stay for warnings) and *Status brightness* (`peak`, 0.75 when not given). Every one is a
live address: `/source/<id>/style` (`orb`, `minimal`, `neon`, `retro`, or 0 to 3),
`show_laptop`, `show_wifi`, `show_phone`, `show_labels`, `show_ssid`, `color` (`#rrggbb`, or
`auto` for the style's own), `peak`, `layout` (`auto`, `row`, `stack`) and `wide` (the
place's width over its height, measured when the panel is put on a surface). On Windows the
battery and the Wi-Fi are what Windows reports, and the phone's battery comes from the card
Phone Link writes for the Start menu, of which only the battery line is ever read; nothing is
logged. It is read every 20 seconds on a thread of its own while a panel is shown. Whether the Wi-Fi is
connected is known in every language of Windows. When Windows keeps the signal's strength to
itself (it can ask for the location permission first), a connected Wi-Fi says *on*. A song or a
gauge whose reader stopped is taken down after a few seconds rather than left standing. Other
systems show every item as unknown for now.
