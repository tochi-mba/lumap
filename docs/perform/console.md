---
updated: 2026-12-22
related: [cues.md, go-live.md, control.md]
---
# The Perform console

Every button you run the show with, and why one is greyed out.

## Perform

**Perform** is the workspace you run the show from. It has a bar across the top, the cues on the left
and the music and controllers on the right.

### The bar across the top

This is the [safety bus](../reference/glossary.md#safety-bus). It stays when you go live.

| What | What it does |
|---|---|
| **GO** | Fades to the next cue. `Space` does the same |
| **Back** | Goes to the cue before |
| **Stop all** | Stops the fade, the cues that would follow, the countdown and the music. The look stays |
| *Next: 3 · Finale* | The cue GO will fade to |
| The clock | How far the show is, in a [list that runs itself](self-running-list.md) |
| **Pause show**, **Show position**, **From the top** | Hold the show, move it, or start it again |
| The fade bar | How far the running fade is |
| **Blackout** | The wall goes dark. The songs and the ambient sound go silent, and run on. While it is on the button says **End blackout**. Before you go live, this button is in the top bar |
| **Master** | The brightness of everything |
| **Music level** | How loud the songs are |
| The meter | How loud lumap's own sound is now. It says *no meter* when the songs are played one by one by ffplay. **Music level** then counts from the next song |
| **GO guard** | Ignores a second GO that comes too soon. See [Cues and GO](cues.md#stop-a-doubled-press) |

Under it are the health pills, and before you go live a small monitor for each projector. Red means trouble.
Point at a pill to read more. Before you go live, click one to open the **Control** tab.

| Pill | What it can say |
|---|---|
| Projector, only while live | *Projector: on*, *Projector: off*, *Projector: unplugged*, *Projector: not full screen* or *Projector: in a window* (it is not on a display of its own) |
| Camera | "on", or what is wrong with it, such as "frozen" or "not connected" |
| MIDI | The controller's name, or *MIDI: off*, *MIDI: not connected*, *MIDI: did not open*, *MIDI: unplugged* |
| OSC | Its port, or that it is off or not listening |
| Remote | Whether the [phone remote](../interactive/phone-remote.md) is on |
| Sound | *Sound: ready* or *Sound: no player*, when the show has songs |
| Power | When power saving is on or the battery is low |

### The left side: the cues

Three choices at the top:

- **Storyboard**: the cues as cards with a picture. See [The Storyboard](cues.md#the-storyboard).
- **Cue list**: the cues as a list with exact times. The **Recording** card and *Takes and beat cut* are
  here too.
- **Layers**: the surfaces and what is on them.

**Show me how it looks**, under them, goes through the cues with the projector on, takes a photo of the
wall for each and says what could be better.

### The right side: two tabs

- **Show**: **Party now**, and the cards **Music**, **Beat & energy**, **Show maker** and **Setlist**.
- **Control**: the cards **Keyboard**, **Phone remote**, **Control from other apps (OSC)**, **Camera**,
  **MIDI** and **Smart Home & Webhooks**.

**Room ambient**, above the tabs, opens a few switches for the room, such as **Evening wind-down**.

## Greyed-out buttons and the countdown

Point at a greyed-out button to see the reason:

| Button | It says | What to do |
|---|---|---|
| **GO** | *No cue to fade to* | There are no cues, or the last one is on. Press **GO** on a cue's own card |
| **GO** | *Held by the GO guard: a doubled press does not skip a cue* | Wait a moment |
| **Back** | *There is no cue before this one* | You are at the start |
| **Stop all** | *Nothing is running* | Nothing to stop |
| **GO guard** | *Locked while the show is live* | Unlock the editor to change it |

### Count down before the show

1. In **Perform**, choose **Cue list**.
2. Tick **Countdown**.
3. Set how long it is *lasting*, from 1 to 120 seconds.
4. Type what it is *saying*. *Show starting* is there at first.
5. Press **GO**. The projectors count down, and then the first cue comes.

While it counts, GO says "GO NOW" and the seconds left. Press it to skip the rest. **Cancel countdown**
stops it, and no cue goes. **GO** on one cue's own card never counts: it goes to that cue at once, and ends
a countdown that is running. After the first cue has gone, GO does not count down again.
