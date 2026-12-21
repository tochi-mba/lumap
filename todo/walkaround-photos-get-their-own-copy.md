---
id: walkaround-photos-get-their-own-copy
title: Walkaround photos get their own copy when the new place already holds some
status: open
priority: 3
area: session
files: [crates/lumap-session/src/scan/home.rs]
depends: []
added: 2026-12-21
---
After Save As into a folder that already holds another show's walkaround photos, this show's photos stay in the old place (said in the status bar), because the folder name is fixed and the show file does not name it. Give walkaround folders the take scheme scans have. Optional: say before saving that another show's scans are there and stay as they are.

## Docs & ADRs to update
docs/rig/scan-details.md
