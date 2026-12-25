---
id: docs-developer-reference-remote-and-lab
title: The phone remote HTTP API gets a page, and the lab page is split by group
status: open
priority: 3
area: docs
files: [docs/interactive/phone-remote.md, crates/lumap-control/src/lab/actions.rs, docs/developers/lab.md, docs/developers/build-on-lumap.md, docs/nav.json]
depends: [docs-snippets-are-checked-in-ci]
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

1. The remote's routes are one paragraph in the middle of a user page (`docs/interactive/phone-remote.md`, "API requests use JSON"). Give them a page under `docs/developers/`: every route, its body, answer and errors, which role may call it (`crates/lumap-control/src/web/roles.rs`), the live connection `GET /api/v1/events` with each event, and `POST /api/notify`. The user page keeps one sentence and a link.
2. `docs/developers/lab.md` is one very long page. Split it by group: looking, doing, scanning, the companion, performance. The endpoint names are right as of 2026-12-22. Headings that old links use (`#endpoints`, `#post-labpreview_clip-motion-preview`) keep working. Three comments in the code are out of date where the page is right; put them right in the same change: `recording`'s `name` stands in place of the show's name, not of the time (`crates/lumap-control/src/lab/actions.rs:340`; `crates/lumap-app/src/editor/record/app.rs:375`), `step` is 1 to 5 for Rig, Design, Ambient, Interactive and Perform (`actions.rs:29`), and `/lab/vision/snap` takes points in the scan photo's pixels, not the projector's (`crates/lumap-app/src/editor/lab/images/mod.rs:785`).
3. The project file: every table and key of `.lumap.toml` with type and default, on `docs/reference/project-file.md`. Look first whether `docs-rewrite-get-started-and-reference` has it.

These are two or three changes: split again when taken.

## Docs & ADRs to update

- User documentation pages: a new page under `docs/developers/`, `docs/developers/lab.md`, `docs/interactive/phone-remote.md`, `docs/reference/project-file.md`, `docs/nav.json`.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
