---
id: busy-computer-warning
title: Say when the computer is too busy to play the show
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/pace.rs]
depends: []
added: 2026-12-08
---
A show played at about 5 fps while a build ran, and nothing said so. Under 20 fps for some
seconds while live: "The computer is busy: playing at N fps" on screen, a `busy` flag in the
lab's state, and a warning on the go-live sheet.

Done: tests with fake frame times, a UI test, docs.
