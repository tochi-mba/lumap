---
updated: 2026-12-22
related: [self-running-list.md, console.md]
---
# Cues and GO

Keep a look as a cue, and fade from one to the next.

A **cue** is a snapshot of the look (every surface's opacity and visibility, whether each projector
is on and its levels, whether films play, loop and how fast, and the room lamp) plus a fade time.

- **Keep this look as a new cue** (Perform, *Cues*) keeps the live look as a new cue after the selected
  one, with the name and fade typed above it (in [a list that runs itself](self-running-list.md),
  where the show is). Cues are cards: click one to select it, then
  rename it (its id, used by OSC, stays), change its fade, **Save what is on now into this cue** with the live look (point at it for what would change),
  or delete it. Drag a card by its six dots to reorder, or press `Alt+Up` or `Alt+Down` while
  its name has the keyboard; right-click, or press *...* on the card, for GO, update, move and
  delete, and for **Big moment with this cue**: the room effects on the wall do their
  [big moment](../design/room-effects.md#big-moment-now) once the cue has faded in.
- **GO** (`Space`, the big GO on the bar across the top of Perform, a cue's own GO button,
  `/cue/go`, `/cue/<id>/go`, a MIDI button, the phone) fades to the next cue: numbers
  interpolate, booleans switch half way. Beside GO, *Next* names the cue it will fade to; the
  running cue carries a *live* pill. GO stops at the last cue rather than starting the list
  again: GO a cue by name to go back. **Back** (`/cue/back`) fades to the cue before the live
  one. In a list that runs itself it works as in a music player: more than two seconds into a part
  it goes to the start of that part, pressed again to the one before. GO and Back pass over the
  hits of a made show, and move a song that plays without stopping it. **Stop all** freezes a fade
  where it is.
- The **GO guard** on the same bar (`/show/go_guard`, 0 to 5 seconds, 0 is off) ignores a
  second GO of the next cue that comes that soon after one, wherever it comes from: a doubled
  press does not skip a cue. A cue's own GO and Back are never held.
- **Blackout** (`B`) and **master** are always live and are not part of a look you keep.

## The Storyboard

Perform opens on the **Storyboard**: the same cues, drawn as a row of cards you can read at a
glance. A moment is one cue that is a part of the show (the hits of a made show are not moments:
they hide behind the moment they flash in). Each card has a small picture of the room with the
surfaces this moment lights in its colours, the moment's name (double-click it to rename), and two pills.

- The timing pill says when the next moment begins: *Until next song part* (a made show on a
  song), *Stay for 10 s* or *Stay for 20 s*, any other length under *Custom seconds...*, or
  *Wait for my click* (pick **Wait for my click (Next)**: the show holds until GO). Point at the
  pill to see when the moment starts in the show.
- The transition pill says how the moment comes in: **Snap on the beat** (no fade), **Smooth fade
  (1 s)**, **Slow melt (3 s)** or *Flash blackout* (a fast 0.15 s fade). Another fade length shows
  as its seconds.
- *Beat flashes: On* (or *Off*), on a moment of a made show, turns that moment's hits on or off
  in one click.

Under the pills, **Play** goes to that moment now (the card of the moment that is on carries a
*live* pill and scrolls into view as the show runs), **Remix look** tries another colour and speed on just
this moment, leaving the rest of the show as it is (press it again for another; `Ctrl+Z` brings
the last one back), *Copy* duplicates the moment, and the bin deletes it (one undo step). Drag a
card by its dots to move it. With a card selected, the `Up` and `Down` arrows move between moments
and `Enter` plays the selected one.

**+ Save current room as moment**, above the cards, keeps whatever is on the walls now as the next
moment, named "Moment 1", "Moment 2" and so on, with a smooth 1 s fade. With one moment or none
the Storyboard shows *Start your show in 3 steps*: **Add a song** or *Quick-make from song*,
paint a look on your walls and save it as a moment, then *Preview in Practice Wall*.

Click or drag along the song strip on the right (the *Beat & energy* card) to put the show
there: the moment that is on at that point of the song becomes the current card, the Practice
wall shows its look and the music plays from there. While you drag, the card under the strip
comes into view; the show itself moves when you let go. With the show stopped, this starts it
from that point.

**Cue list**, beside **Storyboard** at the top of Perform, shows every cue as a row with its exact
times and hit toggles, for stage operators; **Storyboard** goes back. Either view works on the
same cues. An older show opened from its file, whose cues wait for GO, opens on the cue list;
lumap remembers the view you picked while the show is open, and the show file does not change.

## Change a cue quickly

Right-click a cue for *Quick fade*: *Cut (0 s)* changes at once, the others take 1, 2 or 5 seconds.
*Save what is on now into this cue* is there too: it overwrites the cue with what is on the
wall now. Undo brings the old one back.

A cue can set more than that: an address you wrote into it in the show file, such as `/show/master`,
its big moment, or the colour and speed *Remix look* gave it. Saving into the cue leaves those in it, and lumap says
how many: *Changed 2 settings in Opening. Kept 3 more that it sets.* A colour or a speed the cue
sets takes what is on now. What belongs to a surface, projector or content that has left the show
goes, and so does ending a blackout: a cue you save again leaves a dark wall dark. In the **Cue
list**, *Also sets 3 more things* on the selected cue lists them; point at one for its address. To
be rid of them, keep the look as a new cue and delete the old one.

When a controller is the room lamp, a cue that has its light in it shows a small colour beside its
name. Click that to change the colour of the light in this cue.
