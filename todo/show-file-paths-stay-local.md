---
id: show-file-paths-stay-local
title: A show someone sent cannot make ffmpeg fetch a URL or open a network share
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/lib.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (updater, installer, subprocesses). A media path in a show can become a URL (show opened by bare file name) or a \\host\share path handed to ffmpeg (lumap-sources lib.rs 376-382; session state/editor_ops.rs 22-28; video/mod.rs 112). Make the base dir absolute, refuse \\ and scheme://, pass -protocol_whitelist file,pipe. Also plausible: the elevated firewall Fix it and start-with-computer build PowerShell from a path escaping only the straight quote (lumap-control platform.rs 187-198; live_input/startup.rs 114-121): pass the path by environment variable.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
