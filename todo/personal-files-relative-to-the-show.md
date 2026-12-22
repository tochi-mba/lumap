---
id: personal-files-relative-to-the-show
title: Widget files, the companion's face and own sounds are found beside the show, like films are
status: open
priority: 3
area: app
files: []
depends: []
added: 2026-12-22
---
Read from the code, not run: a widget's path (lumap-sources widget/files.rs), the companion's avatar and rig pictures (companion/mod.rs, companion_rig.rs), and custom clock, controller and gyro sounds (audio/spatial_sfx.rs) are opened as written, never resolved against the show's folder, so a relative name means the folder lumap was started in and Save As, which makes a widget's relative path relative to the new folder, can break it. That is why Pack to send leaves these files out (crates/lumap-session/src/pack.rs, leave_own_files). Wanted: each goes through lumap_sources::resolve with the show's folder; then the pack can offer to take them (off by default for a to-do list, a calendar and photos). Done: a test per kind with a relative name. UI/UX: the pack window's list of what stays gets shorter.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
