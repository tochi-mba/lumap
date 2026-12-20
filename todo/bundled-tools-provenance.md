---
id: bundled-tools-provenance
title: The bundled ffmpeg and Python say where they came from and carry their licences
status: open
priority: 1
area: installer
files: [installer/fetch-ffmpeg.ps1]
depends: []
added: 2026-12-20
---
Review 2026-12-20. fetch-ffmpeg.ps1 10-11, 24-25 (commit d9c28235) switched to another GitHub organisation and re-pinned the hash in the same commit: the owner confirms the organisation from BtbN's own page and the script records the link, or it is re-pinned from BtbN/FFmpeg-Builds. The LGPL source offer is two upstream addresses the script itself says get deleted (61-67): attach the source revision to lumap's own release. fetch-python.ps1 bundles 3.12.8 and overwrites its LICENSE.txt with a pointer (13, 36, 50-56) while NOTICE.md 26 says the licence is beside it. Pin spout2-rs =0.1.1 with a note of who read its build script. Remove unused fs4 (lumap-app, lumap-session), tempfile (lumap-render), proptest (lumap-session); two tracked .pyc files; .gitignore lacks dist/, .env*, coverage.json.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
