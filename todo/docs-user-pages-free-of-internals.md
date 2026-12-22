---
id: docs-user-pages-free-of-internals
title: No user page names a route, a report id or a crate, and user parts leave the developer pages
status: open
priority: 3
area: docs
files: [docs/rig/controllers.md, docs/interactive/audience-view.md, docs/interactive/phone-remote.md, docs/developers/companion.md, docs/reference/platforms.md]
depends: [docs-rewrite-ambient-interactive-pages, docs-developer-reference-remote-and-lab]
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

1. Report ids, CRC seeds, throttle rates and routes on user pages (`docs/rig/controllers.md`, `docs/interactive/audience-view.md`, `docs/interactive/phone-remote.md`) go under a "How it works" fold on the developer page they belong to, or stay in code comments.
2. What a user does (use a controller as a room lamp, switch the companion on, play the built-in game) stands on a user page under Ambient or Interactive, with a link each way. `docs/developers/companion.md` still describes the whole companion card.
3. `docs/reference/platforms.md` is made from `docs/platforms.json` and has a Proof column of test names: it is listed under Developers, and a user needs a plainer one.

Done looks like: a search of the user pages for `/api/`, `/lab/`, `lumap-core` and `0x` finds nothing but the generated reference pages.

## Docs & ADRs to update

- User documentation pages: the pages named above.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
