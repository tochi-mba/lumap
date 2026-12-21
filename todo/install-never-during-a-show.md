---
id: install-never-during-a-show
title: Install and restart is refused during a show or with an output open
status: open
priority: 1
area: updater
files: [crates/lumap-app/src/editor/panels/settings.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (updater, installer, subprocesses). Install and restart in Settings is not gated on show mode or open outputs (panels/settings.rs 311-331; update/mod.rs 291 takes no Moment), against the updater's own rule. Pass the Moment into Updater::request and refuse, with a test through the real request. Also harden the fetch: --proto =https, and say that the hash comes from the same release (update/worker.rs 30-46).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-21, claude/lumap-todos-1f7576): 2026-12-21: the install gate is done in PR 65 (flow::install_refusal, refused in Updater::request, Settings button greyed with a reason, idle room no longer hides a show or an open projector). Left: harden the fetch (curl --proto =https, and say that the hash comes from the same release; update/worker.rs 30-46).
