---
id: installer-double-click-and-running-show
title: Installer: a double-click opens a show, and it asks before closing a running lumap
status: open
priority: 2
area: release
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The 'Open .lumap.toml projects with lumap' task only adds .toml\OpenWithProgids (installer/lumap.iss 116), so a double-click does not open lumap. Running the installer by hand kills an open lumap after 5 s, a live show included, with no question (prepare-upgrade.ps1 59 '$process.Kill()'). A portable-zip copy 'updates' by installing a second lumap and stays old itself (update/mod.rs 363). Uninstall leaves %LOCALAPPDATA%\lumap without a word; lumap-Setup.exe has no .sha256; the options page is jargon (lumap.iss 68, 70). Updates download unasked by default (flow.rs 17). Done: shows get their own extension handling so a double-click works (smoke-test.ps1 checks it); the installer asks, and refuses while a show is live; the zip says 'download the new zip'; uninstall asks about the kept settings.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
