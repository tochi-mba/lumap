---
id: last-light-lets-you-sleep
title: Last Light never wakes you: dark until you wanted morning
status: open
priority: 1
area: library
files: [crates/lumap-core/src/last_light.rs]
depends: []
added: 2026-12-21
---
With no wake time, the night ends NIGHT_HOURS (7.5) after bedtime and a full wash of light comes on at 06:30. With Real sunset, bedtime is the sunset itself, so the wall is black three minutes after it and lights up at 23:30. With no scan it is dark at half time. Somebody coming back snaps it to full light. Then make it look like a sunset: a gradient, soft light line, ledges that hold the last light. Formulas, colours and lines are in library-audit-light-2026-12-21.md in the session notes (audit of 2026-12-21: 1.5 out of 5).

## Docs & ADRs to update

docs/design/library.md.
