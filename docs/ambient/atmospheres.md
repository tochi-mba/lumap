---
updated: 2026-12-22
related: [first-evening.md, room-switch.md, ../design/style-packs.md, room-lamp.md]
---
# Atmospheres

Whole scenes in one click: a look, a clock, a lamp and a sound.

**Before you start:** open the **Ambient** workspace. It helps to have
[scanned the room](../rig/scan.md) first, so that lumap knows where the picture is sharp.

## Pick one

1. In the left panel, find the **Atmosphere** cards.
2. Press one.
3. If you do not like it, undo (`Ctrl+Z`) brings back the scene you had.

You should see it on the wall at once, unless a show is running: then it waits until the room is quiet.

An atmosphere replaces the whole scene. You can also press one in Perform, under **Room ambient**, and find
them all with `Ctrl+K`.

## The nine

| Atmosphere | On the wall | Sound |
|---|---|---|
| *Warm room* | Candlelight, a clock with hands, what is playing | A fire |
| *Desk focus* | Slow northern lights, a clock with digits, music and devices | A focus hum |
| *Calm night* | Stars and a clock, dim | A night garden |
| *Rainy day* | Rain on glass, a clock with digits, devices | Rain on the window |
| *Sunlit loft* | Sun shafts by day, a slow nebula by night, a sun clock and the day's agenda | *Morning wind*: a breeze, and birds now and then |
| *Vinyl listening room* | Ink behind a turning record, the words of the song, a clock with hands | None, so that the record plays alone |
| *Breath and sanctuary* | A dim nebula, a clock in words and a breath pacer | *Tanpura drone*: four strings plucked in turn |
| *Studio telemetry* | Map lines, a clock, gauges and the status tiles | A focus hum |
| *Fireside and seasons* | Embers with the season drifting over them, a split-flap clock, your habits | A fire |

lumap makes these sounds itself, so there is no file to find.

## What comes with it

- **The clock and panels.** Atmospheres pick surfaces by their part (backdrop on the main stage,
  clock and panels on sharp reading places), skip hidden and keep-dark surfaces, and never place
  widgets over each other.
- **A style pack.** It decides how clocks and panels are drawn. Change it with *Style pack* under
  **Timing, style & daylight**.
- **The room lamp.** It needs a controller with a light. In *Vinyl listening room* it swells
  with the music. In *Breath and sanctuary* it breathes with the pacer, and the controller gives a
  faint swell at each breath. See [The room lamp](room-lamp.md).
- **The time of day.** *Sunlit loft* switches the scene to *Follow real sun*, so that day and night
  change with the sun where you live.

## Change it afterwards

An atmosphere is only a start. Each part is a piece you can move, swap or turn off: see
[Pieces and the room canvas](pieces.md). To keep your version under a name, see
[Save the room as it is](room-behaviors.md#save-the-room-as-it-is).

## If it goes wrong

- **It says to map a surface first:** you are live with nothing mapped. Leave show mode, then
  [map a surface](../design/surfaces.md).
- **No sound:** press `M`, then see [Ambient sound](sound.md).
- **Too bright:** lower *Scene brightness* under **Timing, style & daylight**.

## Related

- [Make the room look good when nothing is on](first-evening.md)
- [Parts of the day](day-parts.md)
