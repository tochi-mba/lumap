---
id: flaky-recorder-slots-test
title: Make the recorder's timing tests independent of the machine's load
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/record/tests.rs]
depends: []
added: 2026-12-08
---
`editor::record::tests::falling_behind_costs_slots_that_are_counted_and_never_a_backlog`
fails about half the time on Windows (frames 7 or 9 where 5 is expected), with or without
recent changes. `stopping_finishes_the_file_and_stopping_before_any_picture_leaves_none`
fails the same way while other builds run on the machine (`outcome.seconds` off 3.5 by more
than 0.1), with the plan's crop `None`, so the code is the same as before it. Find what the count races with (the fake encoder, a thread) and make the test
deterministic.

Done: both pass 20 runs in a row, with a build running alongside.
