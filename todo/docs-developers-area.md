---
id: docs-developers-area
title: The Developers section: its front page and the checked pages are proved, then closed
status: open
priority: 3
area: docs
files: [docs/developers/build-on-lumap.md, docs/developers/companion.md, docs/developers/companion-clients.md, docs/developers/game-kit.md, docs/developers/lab.md, docs/developers/mcp.md, docs/developers/unity.md, docs/nav.json]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14: user pages and developer pages were mixed, and the developer pages were thin where they should be exact. It was too big for one change, so on 2026-12-22 it was cut into parts.

Written in the first part, words only:
- `docs/developers/build-on-lumap.md`, the front page: what a developer can make, and the page to open for it. The section in `docs/nav.json` is in the order of the front page.
- The pages `lab.md`, `companion.md`, `companion-clients.md`, `mcp.md`, `unity.md` and, lightly, `game-kit.md` corrected against the code. `film-kit.md` and `touchdesigner.md` were read against it and needed nothing. `logs.md` and `shelf.md` belonged to other changes and were not read for this.

What is left here: prove that part. Do what `docs/plans/untested/docs-developers-area.md` says (the docs gates, and the front page's table tried once in the app), fix what fails, delete that sheet, and then `todo.py done` this file.

The other parts, each a to-do of its own:
- `docs-snippets-are-checked-in-ci`
- `companion-sdk-clients-send-the-token` (a bug found on the way: the exported clients cannot work)
- `docs-developer-quick-starts`
- `docs-developer-reference-companion`
- `docs-developer-reference-stage-json`
- `docs-developer-reference-remote-and-lab`
- `docs-user-pages-free-of-internals`
- `site-front-page-opens-build-on-lumap`
- `readme-and-examples-name-only-what-works`

## Docs & ADRs to update

- User documentation pages: the pages named above; `docs/reference/glossary.md` and `site/` are made again by `cargo xtask docs`.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: the line is in `CHANGELOG.md` under Unreleased.

Note (2026-12-22, worktree-agent-a95adc820c3663ff7): Written 2026-12-22, not built or run: see docs/plans/untested/docs-developers-area.md
