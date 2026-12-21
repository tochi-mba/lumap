---
id: a-removed-scan-has-a-put-back-button
title: A removed scan comes back with a button
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/panels/unused_scans.rs]
depends: []
added: 2026-12-21
---
Remove unused scans says that to bring one back you move its folder by hand. The marker beside each removed scan already keeps its name and where it was. List what was removed with its date and size, and give each 'Put back'; refuse when a scan of that name is there now, and offer another name. Offer it right after moving too.

## Docs & ADRs to update

The scan page that explains Remove unused scans.
