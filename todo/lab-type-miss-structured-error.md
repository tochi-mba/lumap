---
id: lab-type-miss-structured-error
title: The lab's 'no text field there' error carries a code and a fix
status: open
priority: 3
area: lab
files: [crates/lumap-control/src/lab/errors.rs]
depends: []
added: 2026-12-20
---
Typing at a label with no field answers a bare error: classify_error in crates/lumap-control/src/lab/errors.rs has no case for 'No editable text field', so an agent gets no fix such as reading /lab/ui/tree. Done when the answer has a code and a fix and a route test reads them.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; docs/developers/lab.md where the lab is concerned.
