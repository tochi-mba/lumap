---
id: docs-dead-labels-and-the-list-that-excuses-them
title: Docs: labels the app no longer has are fixed, and ordinary-names.txt stops excusing them
status: open
priority: 2
area: docs
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (docs against the app: every bold, italic and backticked phrase on the 105 guide pages and the README looked up in crates/), not run. Root cause: docs/ordinary-names.txt excuses at least 20 labels that no longer exist, so check-docs passes them. Dead labels: README is worst ('One projector per display', 'Store this look' - now 'Keep this look as a new cue', storyboard.rs 126 - 'Patterns & Solids', 'Feedback host:port', 'Power & Energy Saver'); controllers.md 116-119 (Reset center, Soft brush, Crisp pen); setlists.md 31-33; projectors.md 16; several phone-remote labels. docs/whats-new/0-16.md files unreleased First light under released 0.16.0. 0 of 105 guide pages has a picture and docs/images/steps shows the old four steps; pictures for first-light, the song strip, the aiming aid and the phone tabs are on no to-do (see docs-rewrite-* and docs-screenshots). CONTRIBUTING.md 11 and CLAUDE.md say a 95 % core coverage floor while xtask/src/coverage.rs 26 has 75 % (see coverage-counts-production-code); CONTRIBUTING omits macOS CI and eight xtask ci steps and says 'No unsafe outside a future native Spout module'; README lists six crates of seven and calls Spout 'vendored'. Clean: OSC addresses, /api routes, CLI flags and shortcuts, because those pages are generated. Done: each entry of ordinary-names.txt is checked against crates/ by xtask and a stale one fails; the dead labels are corrected; the README is checked like a guide page; whats-new has a 0.17 page.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
