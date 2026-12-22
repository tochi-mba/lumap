---
id: cli-speaks-on-windows
title: CLI: it prints in a Windows terminal, renders a cue or a time, and validate names the line
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer), read from the code, not run. On Windows the CLI prints nothing in a terminal: main.rs 8 sets the GUI subsystem and nothing attaches a console. lumap render has no --cue or --at. lumap validate gives no line, path or --json though docs troubleshooting.md 379 promises 'with the line'. The examples and docs say schema_version = 1 while the code is at 2. Saving from the editor drops TOML comments and layout (lumap-core project/mod.rs 403), and blackout and master are saved into the show. docs/developers has no build page: prerequisites are split across README, ci.yml and xtask, which skips missing tools quietly. Done: the console is attached when started from one (in lumap-sources live_input/os.rs, the platform module); render --cue N / --at S; validate prints file:line:col and --json; a docs/developers/build.md that works in 15 minutes and xtask says which tool is missing; the comment loss is said in the project-file reference or cured with toml_edit.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
