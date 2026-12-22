---
id: countdown-starts-at-the-next-new-year
title: A new Countdown counts to the next New Year, not to a date in the past
status: open
priority: 1
area: library
files: [crates/lumap-core/src/project/widget.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
Split out of widgets-drawn-for-the-wall on 2026-12-22 (that one gave widgets their surface's shape and the kept still layer). Lines checked against the code that day; nothing was run. It needs nothing from the parts before it but the merge.

The default date is the literal 2026-12-31 in default_target_date (crates/lumap-core/src/project/widget.rs:369), so from New Year's Day 2027 a new Countdown starts in the past. It becomes the next New Year from today's date (1 January of next year).

To settle: the same function is the serde default, so a saved show without the field would count to a different day each year; keep the old literal for reading files and use the new date only for a widget being added. lumap-core reads no clock: pass today in, or set the date where the widget is added. The preset's words are "New Year's Eve show" (line 416): change them with the date, since 1 January is not New Year's Eve.

Done looks like: a test that the countdown's default is the next New Year from today's date, on 31 December and on 1 January too; a test that an old file without the field reads as it does now; the add-a-widget path in the app gives the new date.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Fixed.
