---
id: feature-flags-cli-lab-and-docs
title: Add lumap features CLI, read-only Lab summary, ADR, and user docs
status: open
priority: 3
area: docs
files: [crates/lumap-app/src/cli.rs, crates/lumap-app/src/editor/lab/mod.rs, docs/get-started/files.md, docs/reference/cli.md, CHANGELOG.md]
depends: [feature-flags-settings-ui]
added: 2026-12-30
---
Finish feature flags with scripting inspection, documentation, and an ADR:
- Add `lumap features list`, `lumap features enable <id>`, and `lumap features disable <id>` CLI
  subcommands (respecting show-mode locks and compile-time availability).
- Add a read-only flags summary in `GET /lab/state` (mutations remain LocalUi-only).
- Write an ADR in `docs/adr/` documenting the `FeatureFlags` registry, cautious defaults,
  show-mode lock rules, and LocalUi-only mutation boundary.
- Document user controls in `docs/get-started/files.md` and CLI commands in
  `docs/reference/cli.md` (regenerate `site/` via `cargo xtask docs`).
- Update `docs/terms.json` / `docs/ordinary-names.txt` as needed and add a `CHANGELOG.md` entry.

Done looks like:
- CLI tests cover `list`, `enable`, `disable`, unknown id error, and unavailable feature error.
- Lab test confirms `GET /lab/state` exposes flags read-only and refuses mutations.
- `cargo xtask check-docs` and `cargo xtask check-site-docs` pass.

## Docs & ADRs to update

- User documentation pages: `docs/get-started/files.md`, `docs/reference/cli.md`, `CHANGELOG.md`,
  and the matching `docs/reference/whats-new/X-Y.md` page for `Cargo.toml`'s version.
- UI copy, glossary & validation: `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild
  `site/` with `cargo xtask docs`.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-feature-flags.md` and index entry in
  `docs/adr/README.md`.
- Implementer note: keep CLI help text and docs aligned from one source of truth.
