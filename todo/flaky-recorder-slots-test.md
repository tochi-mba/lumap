---
id: flaky-recorder-slots-test
title: Make the recorder's falling-behind test independent of timing
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/record/tests.rs]
depends: []
added: 2026-12-08
---
`editor::record::tests::falling_behind_costs_slots_that_are_counted_and_never_a_backlog`
fails about half the time on Windows (frames 7 or 9 where 5 is expected), with or without
recent changes. Find what the count races with (the fake encoder, a thread) and make the test
deterministic.

Done: passes 20 runs in a row.
