---
updated: 2026-12-22
related: [recording.md, music.md]
---
# Takes and beat cut

Cut a recording on the bars of the music, and delete the takes you do not want.

A **take** is one recording. A **beat cut** is a new film made from it that changes picture on the beat.

## Before you start

- A [recording](recording.md) made while the show's music played. One without music cannot be cut.
- Songs that lumap has [listened to](music.md#add-songs).
- No show that is live, and no recording that runs. The cut waits for both.

## Make a beat cut

1. In **Perform**, choose **Cue list** and open *Takes and beat cut*, under the **Recording** card.
2. Choose a **Take**. The newest is first.
3. Set **Quiet below**: how quiet a bar must be to count as quiet.
4. With one camera, tick **Leave out quiet bars** to keep only the loud ones.
5. With several cameras, tick the ones that show the whole room, such as "Wide: Main camera".
6. Press **Make the beat cut**. **Cancel the cut** gives it up.

You should see a bar that fills. Then the cut is there, as `<show> - take 01 - cut.mp4` beside the take.
**Open the cut's folder** shows it.

The picture under the choices shows the plan. Loud bars are bright and quiet ones dim. What the cut keeps is underlined,
with a line at each change.

## What it does with several cameras

Quiet bars hold the wide camera, and loud bars step through the others. The films are lined up by the
[sync flash](recording.md#film-with-several-cameras). A line for each camera says whether the flash was found in its film.

## Delete a take

1. Right-click the *Film* line or the *Cut* line of the take, and choose **Delete this take**.
2. The dialog names the film and its size. Tick **Delete its beat cut too** if you want that gone as well.
3. Press **Delete for good**. **Keep it** goes back.

**Warning:** this cannot be undone.

**Show this take in its folder** and **Copy this take's path** are in the same menu.

## If it goes wrong

- **A take is not in the list.** Press **Look for takes again**.
- **The section says that the folder is not answering.** The disk is slow or gone. The list may be out of date.
- **A take cannot be cut.** It was filmed without music, or by an older lumap.
- **A take cannot be deleted.** It is being recorded or cut. Wait until that is over.

## How it works

The pieces are copied out of the film, and nothing is encoded again. So the picture stays as good as it was, and each
change is within half a second of its bar.
