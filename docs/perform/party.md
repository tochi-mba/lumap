---
updated: 2026-12-30
related: [show-maker.md, music.md, go-live.md, ../interactive/phone-remote.md, ../rig/scan.md]
---
# A party right now

One press, one question, and your mapped room dances.

## Before you start

- A room lumap knows: a show with surfaces, or a saved [room spot](../rig/room-spots.md). With neither, lumap
  offers a [scan](../rig/scan.md).
- One or more projectors plugged in, with Windows set to Extend (`Win+P`).

## Start it

1. Press **Party now** on the welcome page, or at the top of the **Show** tab in **Perform**.
2. Say what the room dances to:
   - **Whatever is playing**: music from any app on this computer. Start it before or after.
   - **My songs...**: pick your song files.

That is all. lumap puts the picture on the projector and goes live. The question names the room it uses: the one in
the show that is open, else in the show you opened last, else your newest saved room.

With your own songs, the first look is on at once. lumap listens to the songs meanwhile, and a show made to them fades
in by itself. It starts again after the last song. With music from another app, the looks follow what is heard.

Your own show is not touched. It waits behind the party, unsaved changes and all.

## Guests and their phones

**Let guests join with their phones** is ticked. It means that lumap listens on your Wi-Fi until the party is over, and
shows a code on the wall for 20 seconds. Take the tick away and nothing is opened.

A guest who scans the code can change the lamp and play, and cannot reach your show. Their phone has to be on the same
Wi-Fi. If the page does not open on it, see
[The phone remote's page will not open](../reference/troubleshooting.md#the-phone-remotes-page-will-not-open).

When somebody comes later, press **Show the guests' code** on the line along the top.

## End it

1. To have this party's show again, press **Keep this show...** first. If you press it before the show made to your songs exists, lumap keeps that made show as soon as it replaces the first look and says `Kept as Party 22 December` (using today's date).
2. Press **Party's over: stop and go back** on the line along the top.
3. Press **End the party**. **Not yet** goes back.

The music stops, guest phones are disconnected, and what you had open is back as it was. A phone remote that was
started for the party is off again. Printed guest codes stop working.

When the show made to your songs replaces the first look, the party's show is marked unsaved so you are asked before it is dropped. If you changed the party's show and did not save it, lumap says what would be lost: choose **Keep** to save the party's show to a file first, or **Let it go** to drop the unsaved changes. When the party ended another way, such as from a phone or by closing lumap, it asks *Keep tonight's show?* right after. If a room game is paused by a player pad or Blackout, the banner shows *Game paused by* followed by the reason.

## When something is missing

| What | What happens |
|---|---|
| No mapped room | **Scan my room** goes to the scan, and the question comes back when it is done. **Use the whole wall for now** starts without a scan |
| No projector | The question says so. You can start in a window here. The party moves to the projector when you plug it in |
| Another display than last time | lumap waits for the projector it knows, or asks whether to use the one that is there |
| Nothing is playing | After 20 quiet seconds the look on the wall waits. It goes on when the music does |
| Songs cannot be picked | They need ffmpeg and ffplay. See [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from) |
| The computer is on its battery | The question says how full it is. The screen stays awake while the party is on |
| Your show dims the beam for people | [Beam dimming](../rig/beam-dimming.md) stays on in the party with the same camera and scan map. If no dimming camera is set up, the question warns you before starting |
| A show is live | **Party now** is grey until you unlock the editor |

A party starts at your open show's Master brightness and music volume. If you do not have a beam dimming camera set up,
ask your guests not to look into the projector.

If lumap has to start itself again during a party, your own show opens, not the party.
