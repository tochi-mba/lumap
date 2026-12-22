---
id: docs-site-screen-reader-read
title: Read one docs page from top to bottom with a screen reader
status: open
priority: 3
area: site
files: [site/docs.css, site/docs.js, scripts/check_site.py]
depends: []
added: 2026-12-15
---

The docs were checked by measuring and by keyboard in a headless browser: focus is always visible, search works without a mouse, no page scrolls sideways at 375, 768 or 1366 px. Nobody has listened to a page with a real screen reader.

Read docs/rig/controllers.html, the search with its results, and a page with a table and code (docs/reference/cli.html) in Narrator or NVDA. Check: the order, the names of the three navs, the search count being spoken, 'Copied' being spoken, the heading links not being noise, tables read with their headers.

Done looks like: what was heard is written in the change, with the reader's name, and what was wrong is fixed.

Note (2026-12-15, doc-links): 2026-12-15: also read the keyword links (docs-links-3) and their preview (docs-links-5): is the sentence read once, is Escape clear, and is a page with about eleven such links still pleasant to hear.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
