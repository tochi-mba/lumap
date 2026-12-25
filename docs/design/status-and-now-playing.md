---
updated: 2026-12-22
related: [widgets.md, ../ambient/notifications.md]
---
# Device status and now playing

Show batteries, the Wi-Fi and the song that is playing.

Both panels read what Windows reports. On other systems device status shows each item as unknown, and now
playing has no reader yet. Nothing they read is sent anywhere.

## Put one on a surface

**Before you start:** a [surface](surfaces.md) in Design.

1. Select the surface.
2. In the **Library**, press *Widgets* above the tiles.
3. Click *Now playing* or *Device status*.

**You should see:** the panel on the surface, with your own song or battery on it.

**If it goes wrong:**

- An item says it is unknown: Windows does not report it, or the phone is not linked.
- The Wi-Fi says only *on*: Windows keeps the strength to itself until you let programs use the
  location. The Wi-Fi is connected all the same.
- The panel is hard to read: choose *Minimal*, or a place that is
  [in focus](focus-map.md#put-text-where-it-can-be-read).

In the Ambient workspace both are in the *Ambient content* list, by style, such as *Now playing, atelier*
or *Device status, orb*.

The **Notifications banner** and the **Notifications glow** put the computer's notifications on the wall
(Windows). They have a page of their own: [Notifications on the wall](../ambient/notifications.md).

## More on now playing

**Now playing** shows the title, the artist, the app, the album art and how far the track is. A spectrum
moves with the sound, and a bar shows the speaker volume.

| Setting | What it does | Address |
|---|---|---|
| *Now playing style* | *Atelier*, *Minimal*, *Neon* or *Retro* | `/source/<id>/style` |
| *Show album art* | The cover | `/source/<id>/show_art` |
| *Show visualizer* | The spectrum | `/source/<id>/show_visualizer` |
| *Show volume bar* | The speaker volume | `/source/<id>/show_volume` |
| *Show track progress* | How far the track is | `/source/<id>/show_progress` |
| *Now playing colour of its own* | Lets you set *Now playing colour* | `/source/<id>/color` |
| *Now playing brightness* | The most light it gives, 0.75 when not set | `/source/<id>/peak` |

`/source/<id>/wide` is the place's width over its height. On an Ambient piece's row, *Settings* opens the
same settings.

The bars show the bass at one end and the hats at the other while **React to any music this
computer plays** is on (**Perform**, *Music*: see [Music](../perform/music.md)) or lumap's own
songs play. With it off lumap does not listen to the sound: the bars follow only how loud
Windows says it is.

## More on device status

**Device status** shows the battery of the computer, its Wi-Fi and the battery of the linked phone, each
with a large number and a small label.

| Setting | What it does | Address |
|---|---|---|
| *Status style* | *Orb*, *Minimal*, *Neon* or *Retro* | `/source/<id>/style` |
| *Status layout* | *By shape*, *In a row* or *In a stack* | `/source/<id>/layout` (`auto`, `row`, `stack`) |
| *Show the laptop battery* | The computer's battery | `/source/<id>/show_laptop` |
| *Show the Wi-Fi* | The Wi-Fi and its strength | `/source/<id>/show_wifi` |
| *Show the phone battery* | The linked phone's battery | `/source/<id>/show_phone` |
| *Show status labels* | The small words | `/source/<id>/show_labels` |
| *Show the network name* | Off at the start, so the name stays off the wall | `/source/<id>/show_ssid` |
| *Status colour of its own* | Lets you set *Status colour*. Amber and red stay for warnings. | `/source/<id>/color` (`#rrggbb` or `auto`) |
| *Status brightness* | The most light it gives, 0.75 when not set | `/source/<id>/peak` |

The four styles:

| Style | What it looks like |
|---|---|
| *Orb* | A glass orb that fills like a liquid, a beacon with rings, a phone that fills up |
| *Minimal* | Thin icons inside a thick ring |
| *Neon* | Glowing tubes that flicker when something changes |
| *Retro* | Blocks and figures like an old LCD |

What it tells you:

| You see | It means |
|---|---|
| Light flows upward | Charging |
| A calm glow | Full |
| Amber that breathes | Low, under 20 % |
| Red that pulses once a second | Very low, under 8 %. The whole panel never flashes. |
| *unplugged*, for a few seconds | The charger was just taken off |
| Three, two or one ring | Strong, fine or weak Wi-Fi |
| Dim and crossed through | No Wi-Fi, or no linked phone |

## How it works

The status is read every 20 seconds while a panel is shown. The phone's battery comes from the card that
Phone Link writes for the Start menu. Only its battery line is read, and nothing is logged. When the
program that reads the song stops and does not come back at once, the song is taken off the wall.
