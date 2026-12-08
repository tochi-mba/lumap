---
id: lab-intents
title: One Intent vocabulary for the lab and the panels
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs, crates/lumap-app/src/editor/lab/act.rs]
depends: []
added: 2026-12-08
---
Plan docs/plans/lab-ui-parity.md PR 2: state/intent (Intent, By, says, place, live), Editor::apply, LumapApp::run; act.rs becomes an exhaustive route(Action); undo steps named 'Lab: ...'; an activity record in /lab/state. Done: the compile-time parity and the sample/doc tests.
