---
id: unreadable-setting-falls-to-the-safe-side
title: A setting that cannot be read falls back to the cautious choice
status: open
priority: 1
area: app
files: [crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-21
---
Owner's decision (found 2026-12-21 with settings-keep-the-good-keys). When its own value is unreadable a setting takes its default, and some defaults are not the cautious side: update.mode falls to Download (not Off); record_policy to PlaylistOptIn (not Off, against the owner's rule that shows are not recorded unless asked); assistant.enabled to true; assistant.max_budget_usd to 1.00 and companion_day_limit_usd to 0.25 (a lower limit goes up); assistant.today_cost_usd and today_day to 0 (today's spend count resets); assistant.auto_approve_read_only to true; camera_dot to false (privacy dot hidden). The person is told each dropped key. Suggested: after salvage, a dropped update.mode becomes Off, a dropped record_policy becomes Off, a dropped spend count blocks spending until midnight, camera_dot becomes true. Arrays are dropped whole on one bad entry (recent).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
