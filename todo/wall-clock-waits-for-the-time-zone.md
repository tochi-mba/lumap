---
id: wall-clock-waits-for-the-time-zone
title: A clock on the wall shows no wrong hour in the first second after a start
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-sources/src/live_input/localtime.rs]
depends: []
added: 2026-12-15
---
For a second or two after a start the computer has not said its time zone. The scene, its parts of the day and the automations wait for it (lumap_core::room_clock), but a clock face, a countdown and the agenda are drawn with localtime::utc_offset(), which is 0 until then: a clock on an All day piece shows UTC and then jumps. Only seen outside the UTC zone, or in summer time.

Done when: a clock, a date and an agenda draw nothing (or fade in) until localtime::zone() answers or localtime::unknown() is true, with a test that gives them no zone, then one.
