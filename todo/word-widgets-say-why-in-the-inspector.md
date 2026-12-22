---
id: word-widgets-say-why-in-the-inspector
title: The inspector says why a quote, note, to-do or weather widget is empty, and what it leaves out
status: open
priority: 1
area: library
files: [crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs, crates/lumap-session/src/state/room_health.rs, crates/lumap-sources/src/widget/words.rs, crates/lumap-sources/src/widget/files.rs]
depends: []
added: 2026-12-22
---
Split from words-on-the-wall-tell-the-truth (2026-12-22), read from the code, not run. The wall now
draws nothing when there is nothing true to say, so the computer has to say why. Today the inspector
speaks only of a weather fetch that failed (`weather_trouble`): not of an internet box ticked with no
place typed, nor of a first forecast still on its way, nor of the other three widgets.

This must land together with the drawing change, or a person gets a blank widget and no reason.

Every state that draws nothing, or less than it could, and needs its own line:
- weather, internet not ticked and no words typed;
- weather, internet ticked and no place typed (blank, and nothing says so anywhere today);
- weather, a place typed and the first forecast still on its way;
- to-do, no file named and no words typed;
- to-do, a file named that is not there or cannot be read (also: too large, not UTF-8, on a network
  share): say so, and say whether the typed words stand in for it or the list is blank;
- to-do, a file named that is empty;
- to-do, everything done: the wall shows the ticked items, so say "All 4 done";
- quote with no lines; note with no words.
Already said today: a forecast that could not be had (no internet, no such place), by `weather_says`.

In the inspector, the truth in words with the next step:
- "No weather yet. Tick Allow internet fetch, or type today's weather below."
- "Weather from 14:10. The last try failed: no internet." (`Forecasts::says` has the time and the
  reason; only its wording differs.)
- "This file is empty." and, for a file that cannot be read, that too.
- "Showing 5 of 40: 34 still to do." The wall draws six rows, the last one the count ("+29 more to
  do"); take the numbers from what is drawn (`todo_rows` in words.rs, private today), not a second copy.
- Age is said in words, not by colour alone. Accessible names on every line.
- The phone remote's message box is unchanged.

Done looks like: UI tests that find each line by its words, one per case above.

Also: `Kinetic lyrics`, `Day agenda` and `Countdown` still write instructions or typed samples on the
wall when they have nothing; decide with the same rule.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Fixed.
