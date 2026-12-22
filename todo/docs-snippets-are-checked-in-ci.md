---
id: docs-snippets-are-checked-in-ci
title: Every snippet in the developer pages is checked in the CI gate
status: open
priority: 2
area: xtask
files: [xtask/src/docs.rs, docs/developers, .github/workflows/ci.yml]
depends: []
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

What exists: `cargo xtask check-docs` already parses and validates each `toml` block as a project (`project_problem` and `snippet_problems` in `xtask/src/docs.rs`), unless a `check-docs: fragment` comment stands above it. Nothing checks the other blocks.

What to add, in the same command, so `cargo xtask ci` runs it:
1. `json` blocks parse. A block with `...` in it is a fragment and is marked as one, as for TOML.
2. `python` blocks: `python3 -m py_compile`. `js` blocks: `node --check` on a `.mjs` file. A missing program is a clear message here and a failure on CI.
3. `csharp` blocks: no compiler in CI. Check only that each `/lumap/...` address and each `Lumap*` class named in them exists in `examples/unity-starter/` or in the code.
4. `sh` and `text` blocks: every `lumap <command> --flag` exists in the command line's own list (the source of `docs/reference/cli.md`), and every `/api/...` and `/lab/...` path named on a developer page is a route in the code.
5. Command blocks that name an example project: the file exists.

Done looks like: a test with a made-up bad block of each kind that fails, all pages green, and the time it adds to the gate written in the change. This is gate code, the dangerous kind, never written first: it is built, run and reviewed by someone who did not write it.

## Docs & ADRs to update

- User documentation pages: `CONTRIBUTING.md`, "The docs": what the gate checks and how to mark a fragment.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
