---
id: held-settings-keep-the-days-spend
title: A run that cannot save settings still keeps the day's spend
status: open
priority: 3
area: session
files: [crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-21
---
Review 2026-12-21: when the settings file is held (the system would not let lumap read it), spending is counted in memory but not written, so turning the assistant back on in that run loses the day's spend at the next start. Write the day's spend to a small side file. Also: the main assistant has no daily cap, only the companion (owner decision).

## Docs & ADRs to update
None expected.
