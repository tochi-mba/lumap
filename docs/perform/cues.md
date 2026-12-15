---
updated: 2026-12-15
related: [self-running-list.md, console.md]
---
# Cues and GO

Keep a look as a cue, and fade from one to the next.

A **cue** is a snapshot of every live parameter (opacities, visibility, master, blackout,
output levels, blend widths, transport) plus a fade time.

- **Keep this look as a new cue** (Perform, *Cues*) keeps the live look as a new cue after the selected
  one, with the name and fade typed above it (in [a list that runs itself](self-running-list.md),
  where the show is). Cues are cards: click one to select it, then
  rename it (its id, used by OSC, stays), change its fade, **Save what is on now into this cue** with the live look (point at it for what would change),
  or delete it. Drag a card by its six dots to reorder; right-click for GO, update, move and
  delete.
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
- **Blackout** (`B`) and **master** are always live and are captured by cues too.

## Change a cue quickly

Right-click a cue for *Quick fade*: *Cut (0 s)* changes at once, the others take 1, 2 or 5 seconds.
*Update with the live look* does the same as **Update cue**: it overwrites the cue with what is on the
wall now. Undo brings the old one back.

When a controller is the room lamp, a cue that has its light in it shows a small colour beside its
name. Click that to change the colour of the light in this cue.
