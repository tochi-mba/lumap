---
id: log-paths-in-errors
title: An error in the log names the file, not the whole path
status: open
priority: 3
area: app
files: [crates/lumap-app/src/logging/mod.rs]
depends: []
added: 2026-12-20
---
run.ended with an error carries the error's own text, which can hold the full path somebody typed (with the user's name). The saved report takes the user folder out, the local log keeps it. Shorten paths in error text before it is logged, and fix the verdict's '1 errors'. Done when a test logs an error with a path under the user folder and finds only the file's name.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.
