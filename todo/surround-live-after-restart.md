---
id: surround-live-after-restart
title: Calibrated surround is live after a restart
status: open
priority: 2
area: audio
files: [crates/lumap-app/src/editor/panels/speakers_card.rs]
depends: []
added: 2026-12-20
---
Wiring review 2026-12-20 (153 claims sampled, 17 not true as written; 356 public items with no production caller). By reading, not run: the surround setup is published only from the Settings card (speakers_card.rs 273, 440). Publish at start-up. Also cast files are never deleted (session state/cast.rs 210): call the cleanup at remote stop.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
