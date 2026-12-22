# 0017: The show clock stands still while the computer sleeps

- **Status:** Accepted
- **Date:** 2026-12-22
- **Related todo / PR:** `a-woken-laptops-clock-does-not-jump`

## Context

Show time was the time since lumap started. After a lid was closed for an hour, or a driver held
lumap up for ten seconds, the next frame came an hour later: looks and films jumped, every cue due
in that hour went at once, and a countdown was over before anybody saw it.

## Decision

- `lumap_core::show_clock` is the one place. Its first lines list every clock and what it does.
- What a person watches or waits through **goes on where it was**: looks, films, cues, fades, the
  music, countdowns, timers, the ambient scene. They read show time, and a gap of more than
  `LONGEST_FRAME` (2 s) counts there as one ordinary frame.
- While a song sounds on through a stall, show time **goes on with the song**, by what was heard.
- A time of day, or a promise about one, **follows the clock on the wall**: quiet hours, the parts
  of the day, timed rules, *Quiet until 21:30*, a rule's pause, a question waiting for a yes.
  `Editor::woke_after` brings the ends that are kept in show time forward by what was missed.
- Only a gap where a frame had been asked for is a sleep or a stall. An editor in which nothing
  moves draws no frames, and its clock goes on as before.
- The status line says it, and a screen shown on the wall is covered, as on any waking.

## Alternatives Considered

- **Catching up**, each cue at its time: right for a stall under music, and a burst of light and
  sound after a sleep.
- **Asking the system whether it slept:** another platform concern, and it says nothing of a
  driver that held lumap up.
- **A limit in each user of the clock:** some had one (fades, quiet hours), most did not, and each
  new one would have to remember.

## Consequences

- A new clock is added to the list in `show_clock` first. Show time needs nothing more; an end that
  promises a time of day is kept in UTC, or moved in `woke_after`.
- Show time is no longer the time since lumap started; use `Instant` where that is meant.
