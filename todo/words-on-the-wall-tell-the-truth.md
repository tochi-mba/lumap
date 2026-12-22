---
id: words-on-the-wall-tell-the-truth
title: Quote, note, to-do and weather: nothing invented, open tasks first
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/words.rs]
depends: []
added: 2026-12-22
---
A new weather says 14 C Clear sky as if it were true, one failed refresh replaces a good forecast with an error, and forty to-dos show six finished ones and hide the open ones. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Where it lives (checked 2026-12-22): crates/lumap-sources/src/widget/words.rs (quote, note,
message), kinds.rs (`todo_items`: it reads the lines and keeps the first eight in file order,
ticked or not), weather.rs and forecasts.rs (the reader and what is kept between refreshes), and
the inspector crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs. The kinds
are `QuoteOfDay`, `TodoList`, `MessageBoard` and `WeatherLocal` in
crates/lumap-core/src/project/widget.rs. The numbers are in an audit file in the session notes,
not in the repository. The text above says to wait for `widgets-drawn-for-the-wall`, but
`depends` is empty.

What a person notices today: a weather widget they just added says "14 C Clear sky" before it
has asked anybody, and they believe it. The internet drops once and a good forecast is replaced
by an error. A list of forty to-dos shows six done ones and hides what is still to do.

Done looks like:
- A new weather widget draws no temperature and no sky until a real reading arrives. A test
  renders one with no reading and finds no digits in its text.
- One failed refresh keeps the last good forecast and marks its age; only a reading older than
  the limit is taken away. A test with a fake reader: good, fail, fail.
- To-dos: open items first, in file order, then done ones if there is room, and "+12 more" when
  not all fit. A test with forty lines, six ticked.
- Quote and note: nothing invented. An empty file or no lines gives nothing on the wall, not a
  sample sentence. A test per kind.

UI/UX:
- On the wall, a widget with nothing true to say shows nothing, or its own quiet resting state
  (an empty frame), never made-up words and never an error message: guests read the wall.
- In the inspector, the truth in words with the next step: "No weather yet. Tick Allow internet
  fetch, or type today's weather below." "Weather from 14:10. The last try failed: no
  internet." "This file is empty." "Showing 8 of 40: 34 still to do."
- Age is said in words ("from 14:10"), not by colour alone; a stale reading dims and carries its
  time.
- A sample is allowed only on the Library's tile picture, where it is clearly a picture of the
  widget, not on the person's wall.
- A live show and blackout as any content. Accessible names on the inspector's lines. The phone
  remote's message box is unchanged.
- Guide: docs/design/widgets.md and docs/design/room-widgets.md; CHANGELOG under Fixed.

Split when taken: (1) weather: nothing invented, and a failed refresh keeps the good one.
(2) to-dos: open first, with the count. (3) quote and note.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D11 (the weather source: Open-Meteo is non-commercial; it must be free for this use with at most a credit line; weather-source-licence holds the question).
