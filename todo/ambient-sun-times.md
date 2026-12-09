---
id: ambient-sun-times
title: Ambient day parts follow the real sun, not fixed hours
status: open
priority: 1
area: core
files: []
depends: []
added: 2026-12-09
---
Day parts are fixed hours (golden 16-18, dusk 18-20). In December at 16:30 it was already dark and the room showed golden hour; the scene was held on dusk by hand. Wanted: dawn, golden hour, dusk and night placed from sunrise and sunset computed locally (NOAA solar position algorithm, no internet) for a place the user sets once (or a timezone-based guess they confirm), with the day-time parts stretched between them; a 'fixed hours' option keeps today's behaviour. Done: tests for winter and summer days at two latitudes; the Ambient card shows today's times.
