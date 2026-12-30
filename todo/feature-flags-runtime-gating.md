---
id: feature-flags-runtime-gating
title: Wire FeatureFlags runtime gating into Editor, command bus, workers, and UI entry points
status: open
priority: 2
area: app
files: [crates/lumap-session/src/state/mod.rs, crates/lumap-session/src/settings.rs]
depends: [feature-flags-registry-and-settings]
added: 2026-12-30
---
Wire runtime `FeatureFlags` checks into `Editor`, the command bus, poll loops, background workers,
and UI entry points so disabling a flag stops its listeners and workers cleanly without deleting
or corrupting saved `.lumap.toml` show data.

Requirements:
- Refuse mutations to flags marked `locked_in_show_mode` while a live show is running, returning a
  plain-English error.
- Toggling a flag off stops its listener/worker cleanly (no leaked sockets or busy loops) and keeps
  show content intact so turning it back on restores behaviour.
- Re-use the single `FeatureFlags` metadata registry; do not duplicate flag tables across crates.

Done looks like:
- Unit and integration tests cover disabling/re-enabling flags, show-mode lock refusal, and
  preservation of saved `.lumap.toml` fields.

## Docs & ADRs to update

- User documentation pages: deferred to `feature-flags-cli-lab-and-docs`.
- UI copy, glossary & validation: ensure any new refusal wording is plain English and matches
  `docs/STYLE.md`.
- Architecture Decision Record (ADR / Plans): note any worker lifecycle invariants in the
  feature-flags ADR.
- Implementer note: verify non-LocalUi actors (remote, OSC, MCP, Lab) cannot bypass flag locks.
