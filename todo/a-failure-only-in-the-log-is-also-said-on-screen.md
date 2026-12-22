---
id: a-failure-only-in-the-log-is-also-said-on-screen
title: A failure that is only in the log is also said where the person looks
status: open
priority: 3
area: app
files: [crates/lumap-app/src/logging/mod.rs]
depends: [log-paths-in-errors]
added: 2026-12-22
---
Found 2026-12-22 by the second reader of log-paths-in-errors. Once log lines name only the file, a few failures say their folder nowhere at all, because they were only ever written to the log: 'waiting unticks in ...', the cameras' delays, a scan's list in tape.rs (the reader's list is in docs/plans/untested/log-paths-in-errors.md, Second reading, point b). A person who looks in the log to find which folder failed no longer can. Done looks like: each of those failures is also said on screen in plain words with its whole path where paths are shown today (the status line or the card of the thing that failed), once, not every frame; the log keeps the short form; one UI test per failure finds the words by label. UI/UX: no new dialog; the existing status line and cards; nothing on the projector.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
