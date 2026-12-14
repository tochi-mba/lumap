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
