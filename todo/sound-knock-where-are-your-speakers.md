---
id: sound-knock-where-are-your-speakers
title: "Where did that knock come from? Set up any speakers in a minute, by ear"
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/live_input/os.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/steps/ambient_sections.rs]
depends: [sound-comes-from-where-it-is]
added: 2026-12-15
---
What: a card, *Speakers*, in Settings and one click from the Ambient sound row. It shows the room from
above: the wall at the top, the seat in the middle, every speaker lumap found as a dot round it.

How it goes: press *Find my speakers*. One speaker knocks three times. "Where did that come from?" Click
the place round the seat (or *I heard nothing*). Next one. At the end a small bell walks once round the
room: "Did it go round you?" *Yes* / *Do it again*. Two ordinary speakers need no setup at all: they are
taken as left and right of the wall, and the card says so in one line.

Details that matter:
- Every speaker of every output counts: a 5.1 set is six dots on one output, a Bluetooth speaker is one.
- Kept with this computer's settings, not with the show: the show says where a sound is, the computer
  knows what it has. A show made for six speakers plays on two with nothing to change.
- Kept per set of outputs, by their names. Unplug the Bluetooth speaker and lumap goes on with the rest
  at once, says so once in the status line, and takes it back when it returns, without asking again.
- Each speaker has *Knock again*, its own level and *Leave it out*. A knock is short and at most as loud
  as the ambient sound is set: never a full-volume surprise. It waits for quiet hours
  (`night-gate-and-quiet-hours`) and never starts while a show runs.
- The knock goes through the mixer, so what is tested is what will play.
- Seats face the wall. If `tool-where-you-sit` or `seats-where-you-really-sit` knows the seat, use it.
- Works with the keyboard: the places are twelve named buttons (*Front left*, *Behind* ...), so it can
  be tested through the accessibility tree and used without a mouse.

`audio_outputs()` starts a PowerShell each time: ask on a thread, and again only when the card opens or
an output fails.

Done when: UI tests with a fake player set up a pair, a six-speaker set and two separate outputs; a lost
output falls back within a second in a test and comes back; the pictures of the card are in the change.
Size: medium. Value: 4. Sure: 4.
