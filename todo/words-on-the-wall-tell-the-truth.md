---
id: words-on-the-wall-tell-the-truth
title: Quote, note, to-do and weather draw nothing they do not know, and open tasks come first
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/words.rs]
depends: []
added: 2026-12-22
---
The part of this that is in the drawing (crates/lumap-sources/src/widget/words.rs), split on
2026-12-22. The rest is `new-word-widgets-start-with-nothing-made-up` (the sample words a new widget is
given) and `word-widgets-say-why-in-the-inspector` (the reason, at the computer).

Done looks like:
- On the wall, a widget with nothing true to say shows its title and its frame and nothing else:
  never made-up words, an instruction or an error message. Guests read the wall. A test per kind.
- Weather allowed the internet draws nothing until a reading arrives.
- To-dos: open items first, in file order, then done ones if there is room, and a count when not
  all fit. A test with forty lines, six ticked.
- A to-do file that cannot be read never brings up the sample list.

Already true before this change (read, not run): one failed refresh keeps the last good forecast,
which says from when it is after 90 minutes, is drawn fainter, and goes after two days
(crates/lumap-sources/src/widget/forecasts.rs, with a test of a week with the internet gone).

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Fixed.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D11 (the weather source: Open-Meteo is non-commercial; it must be free for this use with at most a credit line; weather-source-licence holds the question).

Note (2026-12-22, words-writer): Written 2026-12-22, not built or run: see docs/plans/untested/words-on-the-wall-tell-the-truth.md
