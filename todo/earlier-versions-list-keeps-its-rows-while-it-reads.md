---
id: earlier-versions-list-keeps-its-rows-while-it-reads
title: Earlier versions: the list keeps its rows while it is read again
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/versions.rs, crates/lumap-app/src/editor/ui_tests/versions_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by reading, after a test failed on Windows CI. In crates/lumap-app/src/editor/panels/versions.rs, Open::read sets rows to None each time a version is put back or that is undone, so the list collapses to a spinner and grows again when the thread has read it. Undo putting it back and Close stand under the list and jump twice, so a quick press can miss. Done: the old rows stay, with their Put this one back buttons greyed out, until the new ones arrive, and Undo and Close do not move under the pointer when the list gains or loses a row; the spinner is only for the first read. A test through the real window clicks Undo right after putting a version back, without waiting for the list, with the news held back so that it arrives between the press and the release. The waits for three rows in versions_tests.rs go.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a234cf6d0c0ebb6a1): Written 2026-12-22, not built or run: see docs/plans/untested/earlier-versions-list-keeps-its-rows-while-it-reads.md
