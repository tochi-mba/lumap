---
id: log-paths-in-errors
title: An error in the log names the file, not the whole path
status: open
priority: 3
area: app
files: [crates/lumap-app/src/logging/mod.rs, crates/lumap-app/src/logging/paths.rs, crates/lumap-app/src/logging/report.rs]
depends: []
added: 2026-12-20
---
run.ended with an error carries the error's own text, which can hold the full path somebody typed (with the user's name). The saved report takes the user folder out, the local log keeps it. Shorten paths in error text before it is logged, and fix the verdict's '1 errors'. Done when a test logs an error with a path under the user folder and finds only the file's name.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** when lumap ends with an error it writes the error's text into its log. That text can hold a whole path that somebody typed or opened, such as a folder under their Windows user name. The report a person can save and send already takes the user folder out; the log on disk does not. Shorten paths in error text before it is written. Also the run's summary says "1 errors".

**Where it lives:** crates/lumap-app/src/logging/mod.rs (`run.ended`, around line 440; its tests from line 932) and the report's own shortening, which already exists: find it and use the same function, not a second copy.

**UI/UX:** small, but a person reads these words when something went wrong.
- In the log and the report an error names the file only: "could not open show.lumap.toml", not the folders above it. Where the folder matters (two files with one name), keep the last folder: "Shows/show.lumap.toml".
- The verdict reads "1 error" and "2 errors".
- What the person sees on screen is not changed: the app may show them their own full path; only what is written down and may be sent is shortened.
- docs/developers/logs.md says in one line that paths are shortened to the file's name.

**Done looks like:** the to-do's test (an error with a path under the user folder is logged; the JSON file read back holds only the file's name), for a Windows path and a Unix one; a test for "1 error" and "2 errors"; no second path-shortening function (grep). CHANGELOG.md only under fixes, one line.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.

Note (2026-12-22, paths-writer): Written 2026-12-22, not built or run: see docs/plans/untested/log-paths-in-errors.md. The '1 errors' half was already fixed (why.rs, counted).
