---
id: site-front-page-opens-build-on-lumap
title: The website front page opens the Developers area by its front door
status: open
priority: 3
area: site
files: [site/index.html, tests/site]
depends: []
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

`site/index.html` has a band headed "Build on lumap." with cards for the game kit, the companion and the lab, and a link "All developer pages" to `docs.html#developers`. The section now has a front page, `docs/developers/build-on-lumap.md`, which the build writes to `site/docs/developers/build-on-lumap.html`.

Change: the band's main link opens that page. Check the words on the three cards against the front page: the same things in the same order, no route or crate names. The page has to exist in `site/docs/` first (`cargo xtask docs`), or the link check fails.

Done looks like: `cargo xtask site` green, the band looked at on a phone's width and on a wide screen, in both themes.

## Docs & ADRs to update

- User documentation pages: none: the site only.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
