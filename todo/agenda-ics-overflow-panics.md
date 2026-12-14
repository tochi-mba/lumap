---
id: agenda-ics-overflow-panics
title: A huge number in a calendar file cannot overflow the Day agenda's reader
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/widget/agenda.rs, crates/lumap-sources/tests/parsers_prop.rs]
depends: []
added: 2026-12-14
---
Found by the CI worker on PR 46 while writing crates/lumap-sources/tests/parsers_prop.rs: the .ics reader can panic on a hostile or broken file in a debug build and wrap silently in release. ics_duration multiplies an unbounded number (DURATION:P99999999999999W: n * 7 * DAY, then total +=), and Repeat::falls_on computes 12 * self.interval for RRULE:...;INTERVAL=9223372036854775807 with FREQ=YEARLY; ics_events then adds the length to the start. The agenda code was reworked for EXDATE and TZID since (widget/agenda.rs, widget/agenda/tz.rs): check both spots still exist there first. Use checked_mul / saturating arithmetic (or cap a duration at a year and an interval at 1000) so a bad line is ignored. Done: a test with exactly those two lines in a VEVENT returns without panicking, and the property test's ics_line strategy widens its number ranges.
