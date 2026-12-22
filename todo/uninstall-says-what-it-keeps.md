---
id: uninstall-says-what-it-keeps
title: Uninstall lists what lumap keeps on the computer and offers to remove it
status: open
priority: 3
area: release
files: [installer/lumap.iss]
depends: []
added: 2026-12-22
---
Split from osc-on-the-network-asks-who (audit 2026-12-22), checked by reading, not run. Uninstall asks only about %APPDATA%/lumap (CurUninstallStepChanged in installer/lumap.iss). By the audit the web widget's signed-in browser profile, logs, updates, temp uploads and password-store entries stay without a word. installer-double-click-and-running-show also names the uninstaller: do them together. Done: one question that lists what is there in plain words, No by default, saved shows never touched, and smoke-test.ps1 checks a Yes and a No.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice, and the page that describes it.
