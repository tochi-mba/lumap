---
id: docs-developer-reference-companion
title: The companion API reference: every route with its body, answer, errors and token
status: open
priority: 3
area: docs
files: [docs/developers/companion.md, crates/lumap-control/src/web/companion.rs, crates/lumap-control/src/web/routes.rs]
depends: [companion-sdk-clients-send-the-token]
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

`docs/developers/companion.md` was checked line by line against the code, but it is still one long page with a table of routes. Make it a reference:
1. Each route: method, path, which role's token may call it, a request to copy, the answer, each error with what to do next.
2. The event feed: every `kind` with its `data`, and one example of each.
3. How the companion finds a safe spot (SafeMap), with a picture.
4. MCP: each tool with its input, by profile. Better made from `tool_definitions()` and the command list by `cargo xtask reference`, as the OSC page is, than typed.
5. Rust module names and other internals go under a "How it works" fold. No heading is renamed: old links lead to them.

If the page is split, the old addresses keep working (`moved` in `docs/nav.json`).

## Docs & ADRs to update

- User documentation pages: `docs/developers/companion.md`, `docs/developers/mcp.md`, `docs/reference/glossary.md` (made by the build).
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
