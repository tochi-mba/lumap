---
updated: 2026-12-22
related: [show-maker.md, music.md, go-live.md, ../interactive/phone-remote.md, ../rig/scan.md]
---
# A party right now

People are at the door. One press, one question, and your mapped room dances.

## Before you start

- A room lumap knows: a show with surfaces, or a saved [room spot](../rig/room-spots.md). With
  neither, lumap says so and takes you to the [scan](../rig/scan.md).
- A projector plugged in, with Windows set to Extend (`Win+P`).

## Start it

1. Press **Party now** on the welcome page, or in **Perform** at the top of the *Show* tab.
2. Say what the room dances to:
   - **Whatever is playing**: music from any app on this computer. Start it before or after.
   - **My songs...**: pick your song files.

lumap takes the room from the show that is open, else from the show you opened last, else from your
newest saved room, and the question names it. Then it puts the picture on the projector, goes live
and starts. That is all.

With your own songs the first look is on at once and the songs play. lumap listens to them
meanwhile, and the show made to them fades in by itself. The wall then changes when a song does, and a
part that comes back brings its look back ([Show maker](show-maker.md)). It starts again after the last song. With
music from another app the looks follow what is heard, for as long as it plays.

Your own show is not touched. The party is a show of its own: what you had open waits behind it,
unsaved changes and all. Those changes are written to its autosave before the party begins, and when
they cannot be, the party does not begin and says why.

## Guests and their phones

**Let guests join with their phones** is ticked, and the line under it says what that opens: lumap
listens on your Wi-Fi until the party is over. Take the tick away and nothing is opened. With it, lumap
starts the phone remote if it was off and puts a code on the wall for 20 seconds. It is always the *Guest* link: whoever scans it can change the
lamp and play, and cannot reach your show. Their phones have to be on the same Wi-Fi as this
computer. Windows may ask once whether lumap may use the network. Press **Show the guests' code**
on the line along the top when somebody comes later.

## End it

Press **Party's over: stop and go back** on the line along the top, or *Party's over* on the owner's
phone. lumap asks once. Then the music and the show stop, guest phones are disconnected, a phone
remote that was started for the party is off again, and what you had open is back as it was. A
show that was running comes back paused where it was. Opening another show, starting the playlist or
closing lumap ends the party too, and sends the guests home just the same. An update is never installed
during a party.

To have this party's show again, press **Keep this show...** before you end it. It is saved to a file of
its own, never over the show that waits.

If you changed something in the party's show and did not save it, lumap says once what would be dropped.
**Keep it as a show** saves it beside the show you opened last. When the party was ended from a phone, by
another show or by closing lumap, the question comes right after, and **Drop the party's show** lets it go.

## When something is missing

| What | What happens |
|---|---|
| No mapped room | *Scan my room* goes to the scan, and the question comes back by itself when the room is scanned. *Use the whole wall for now* starts without a scan. |
| No projector | The question says so. You can start without one: the party is in a window here and moves to the projector when you plug it in. |
| Another display than last time | lumap waits for the projector it knows, or asks with one press to use the display that is there. |
| Nothing is playing | After 20 quiet seconds the look on the wall waits. It goes on when the music does, also after ten minutes. |
| lumap cannot hear the other app | The looks go on by themselves. The line along the top says when the app protects its sound. |
| Songs cannot be picked | They need ffmpeg and ffplay. See [Files, settings and updates](../get-started/files.md). |
| None of the files is a song | lumap says so and follows what is playing on this computer. |
| The computer is on its battery | The question says how full it is. The screen stays awake while the party is on. |
| The speaker plays late | With your own songs the looks wait for the sound, as in any show ([Music](music.md)). |
| Your show dims the beam for people | The party's show does not: it opens no camera, so [eye-safe beam dimming](../rig/beam-dimming.md) is off until your own show is back. |
| A show is live | **Party now** is grey until you unlock the editor. |
| Somebody is asleep next door | lumap adds no sound of its own, so your music's volume is all there is to turn down. |

If lumap has to start itself again during a party, your own show opens, not the party. Changes you had not saved
come back with it. After a crash lumap offers them when you open that show, or at the start for a show
that was never saved.
