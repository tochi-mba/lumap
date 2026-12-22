---
id: a-recent-show-that-will-not-open-is-marked
title: Recent shows: a file that would not open says so beside its name
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/opening.rs]
depends: []
added: 2026-12-22
---
Left over from a-show-that-will-not-open-says-so. The recent list keeps a show whose file would not open but does not mark it, and a failure from inside lumap is a message without buttons: the autosave and earlier version are offered only when lumap is started with the file. Done: the row says 'could not be opened' until the file opens, and opening it from inside lumap offers the same ways out as the start-up card (opening.rs, NotOpened); a UI test opens a broken recent show and finds both. Also: a CLI test that starts the real lumap binary (lumap show broken.lumap.toml) needs a display; today the UI tests go through first_show and welcome, the two functions run calls.

Also (lead, 2026-12-22): after opening an autosave or an earlier version of a show that would not open, the place the next Save will write is said where it stays readable (not only briefly on the status line). The window title stays as it is.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
