---
id: person-comes-first
title: The person at the editor comes first: busy detection, 409, paces
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/plugin.rs, scripts/lab/lab.py]
depends: []
added: 2026-12-08
---
Plan docs/plans/lab-ui-parity.md PR 5: lab edits wait while the person drags, types or has a modal open (409 after 10 s); /lab/ui clicks go through AccessKit Click; the pace action (instant/watch/slow) with scaled timeouts. Done: test 6 of the plan.
