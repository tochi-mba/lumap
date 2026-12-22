---
updated: 2026-12-22
related: [go-live.md, ../get-started/files.md]
---
# Setlists

Play several saved shows in a row.

The **Setlist** card (Perform, *Show* tab) plays several saved shows in a row: each one opens, runs
from its first cue, rests for its gap and hands over to the next, and the room returns to the
ambient scene at the end. *Record this show* films one while it plays, unless
*Record by itself* on the Recording card is *Never*. A
show with a *Countdown* counts down on the projectors before it opens ("Next: finale").
Name the list and **Save setlist** to keep it as a `name.lumap-setlist.toml` file (shows in its
folder are written relative to it, so the folder can move to the show computer); **Open
setlist** brings one back, and **Open last setlist** (here and in LIVE LOCK) reopens the one
saved or opened last. During a show (live, or with a projector window open) the next show
opens while the last one stays on the projectors: it takes over and starts its first cue once its
films and pictures have their first picture, or after five seconds at most, so its opening never
plays to empty surfaces. The status line says the next show is opening meanwhile, and a film or picture
that fails to open is said after the line that names the show playing, never instead of it. Outside a show the next
show opens at once. In LIVE LOCK the **Setlist** section lists the shows with the one
on marked, says where it is (*Show 2 starts in 5 s*), and has **Play setlist**, **Next show**,
**Stop setlist** and **Open a setlist**.

A setlist that names a show on another computer (`\\computer\share`) is not opened. Copy that show to
this computer and make the setlist again with the copy.

## Fill the list

1. Save your show, open the *Setlist* card and press *+ Current show*. *+ Add show…* picks
   another saved one.
2. Set *Pause between shows*, the rest after a show, and *Count down before each*, how long the projectors count down
   before it.
3. Tick *Return to ambient at the end* if the room should go back to its
   [ambient scene](../ambient/room-switch.md) afterwards.

## Change the list while it runs

You can add shows, take them out and move them while the setlist plays. No show is skipped or
played twice by it:

- The show that is on stays where it is, and nothing moves past it. The arrows that would do that
  are greyed out and say why. The shows above it have been; the ones below it are still to come, in
  the order you see.
- **Remove** on the show that is on takes it off the list. It plays on to its end, and then the next
  one comes.
- **Remove** on the show that is counting down brings the one after it. That one never starts sooner
  than the countdown said.

The status line says what comes next each time. To play a show again, add it once more with
*+ Add show…*, or press *Play from here* on it.

Right-click a show in the list to move it or take it out. *Record it when it plays* there is the same
as *Record this show*.
