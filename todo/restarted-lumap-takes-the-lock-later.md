---
id: restarted-lumap-takes-the-lock-later
title: A restarted lumap that started without the lock takes it later
status: open
priority: 2
area: app
files: [crates/lumap-app/src/one_lumap.rs]
depends: []
added: 2026-12-21
---
Review 5 (2026-12-21). After a lost graphics device the old process can hang in the driver, so the restarted lumap waits 20 s for the one-lumap lock and then starts without it (one_lumap.rs guard, main.rs editor_alone, lumap-session recover.rs about 246-250). For the rest of its life it holds no lock, so a later start by hand makes two lumaps fighting over projector windows, ports and settings. Keep asking for the lock on a background thread after the 20 s, take it when the old process ends, and keep the file in the running editor. Also from the same review: different rules taking turns still leave an Undo step each; the rule try (rule_tries.rs) keeps whole snapshots; the content thread's take_open_errors still replaces the status line.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
