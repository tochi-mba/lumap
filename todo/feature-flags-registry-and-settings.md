---
id: feature-flags-registry-and-settings
title: Add typed FeatureFlags registry in lumap-session settings.toml
status: open
priority: 2
area: session
files: [crates/lumap-session/src/settings.rs, crates/lumap-session/src/lib.rs]
depends: []
added: 2026-12-30
---
Add a typed `FeatureFlags` registry persisted under `[features]` in `settings.toml` with
per-field salvage and cautious defaults on corrupt or unreadable entries.

Cover: AI Assistant/Co-Pilot, AI Companion, Kinect depth bridge, Hand tracking, Spout live input,
Phone remote, Network OSC, Web pages on surfaces, Smart home webhooks, Ambient & automations,
Built-in games, Local lab API, and Experimental features.

Include static metadata per flag:
- `id`, human-readable label, category, and one-sentence plain-English description
- `default_enabled` (cautious defaults)
- `requires_restart`
- `locked_in_show_mode`
- compile-time availability (for example `spout` and `hands` feature gates)

Done looks like:
- `FeatureFlags` loads, saves, and salvages cleanly in `settings.toml` with round-trip and
  corrupt-field unit tests.
- Unavailable compile-time features report their build availability accurately.
- No em-dashes, ASCII only, file lengths under 1000 lines.

## Docs & ADRs to update

- User documentation pages: N/A until `feature-flags-cli-lab-and-docs`.
- UI copy, glossary & validation: N/A until `feature-flags-settings-ui` and
  `feature-flags-cli-lab-and-docs`.
- Architecture Decision Record (ADR / Plans): draft `docs/adr/NNNN-feature-flags.md` when
  finalising registry metadata and show-mode locking rules (or in `feature-flags-cli-lab-and-docs`).
- Implementer note: keep defaults aligned with existing cautious settings in
  `docs/get-started/files.md`.
