---
id: the-companions-question-has-an-id
title: A question the companion waits on is marked as one, not told by its last sentence
status: open
priority: 3
area: control
files: [crates/lumap-control/assets/remote-companion.js]
depends: []
added: 2026-12-22
---
The phone shows Yes and No when the last words end with "Say yes, or tap Yes in lumap." (a test guards it). Send the open question with an id in the state instead, and send the id back with the answer, so a yes can never reach a newer question.

## Docs & ADRs to update

docs/interactive/phone-remote.md.
