---
id: source-inspector-test-flakes
title: The source inspector's pattern test fails about one run in fifteen
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/ui_tests/slider_tests.rs]
depends: []
added: 2026-12-22
---
editor::ui_tests::slider_tests::source_inspector_edits_test_pattern_and_spout_sender fails now and then on Linux (twice in about thirty runs by the fourth crew's lane): the pattern stays Grid where Ramp was picked. Wanted: find the missed click or frame and make the test certain without weakening what it checks. Done: two hundred runs in a row pass.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
