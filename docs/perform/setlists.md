---
updated: 2026-12-22
related: [go-live.md, recording.md, ../get-started/files.md]
---
# Setlists

Play several saved shows in a row.

Each show opens, runs from its first cue, rests for a moment and hands over to the next.

## Before you start

- Two or more shows, each saved in a file.
- Each with cues that [follow by themselves](self-running-list.md), or somebody to press GO.

## Make a setlist

1. Open **Perform**, then the **Show** tab on the right, and find the **Setlist** card.
2. Press **+ Current show** to add the show that is open. It must be saved.
3. Press **+ Add show...** to pick another one.
4. For each show, set **Pause between shows**: the rest after it.
5. Set **Count down before each**: how long the projectors count down before it opens.
6. Tick **Return to ambient at the end** if the room should go back to its
   [ambient scene](../ambient/room-switch.md).
7. Press **Play from start**.

You should see "Playing show 1 of 3" and the first cue on the wall.

**Play from here** on a show starts there. **Skip next** goes on to the next one, and **Stop playlist** ends it.

## Keep it

Type a **Setlist name** and press **Save setlist**. It becomes a `name.lumap-setlist.toml` file. If the shows are in the
same folder, you can move the folder to another computer. **Open setlist** brings one back, and **Open last setlist**
the one you had last.

A setlist that names a show on another computer (`\\computer\share`) is not opened. Copy that show here and make the
setlist again.

## During a live show

On the right of the live console, **Setlist** lists the shows with the one that is on marked, and says where it is, such
as "Show 2 starts in 5 s". It has **Play setlist**, **Next show**, **Stop setlist** and **Open a setlist**.

The last show stays on the wall while the next one opens. The next takes over when its films and pictures are ready, or
after five seconds at most.

## Record the shows

Tick **Record this show** on a show to film it while it plays. When the tick is grey, the card says that
*Record by itself* is *Never*. Change it on the **Recording** card, under "Record every show by itself". See [Record the show](recording.md).

## Change the list while it runs

You can add shows, take them out and move them. No show is skipped or played twice.

- The show that is on stays where it is. The ones below it are still to come, in the order you see.
- **Remove** on the show that is on takes it off the list. It plays to its end, and then the next one comes.
- **Remove** on the show that is counting down brings the one after it, never sooner than the countdown said.

To play a show again, add it once more, or press **Play from here** on it. You can also right-click a show to move it,
record it or take it off.
