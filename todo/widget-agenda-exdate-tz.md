---
id: widget-agenda-exdate-tz
title: Day agenda: EXDATE and named time zones in .ics
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/widget/agenda.rs]
depends: []
added: 2026-12-14
---
agenda::ics_events reads RRULE, UTC (Z) times and floating local times but ignores EXDATE (a cancelled repeat still shows) and treats TZID= times as local. Read EXDATE (date and date-time forms) and, for TZID, at least the offset from a VTIMEZONE block in the same file. Done: both read, tests with literal .ics snippets.

Also found while writing `crates/lumap-sources/tests/parsers_prop.rs`: the reader can panic on
a hostile or broken file in a debug build (and wrap silently in release). `ics_duration`
multiplies an unbounded number (`DURATION:P99999999999999W`: `n * 7 * DAY`, then `total +=`),
and `Repeat::falls_on` computes `12 * self.interval` for `RRULE:...;INTERVAL=9223372036854775807`
with `FREQ=YEARLY`; `ics_events` then adds the length to the start. Use `checked_mul` /
`saturating_*` (or cap a duration at a year and an interval at, say, 1000) so a bad line is
ignored. Done also means: a test with exactly those two lines in a VEVENT returns without
panicking, and the property test's `ics_line` strategy may then widen its number ranges.
