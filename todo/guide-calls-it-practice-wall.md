---
id: guide-calls-it-practice-wall
title: The guide calls the button what the screen calls it: Practice wall
status: open
priority: 3
area: docs
files: [docs/get-started/wall-sim.md, docs/perform/go-live.md, docs/reference/shortcuts.md, docs/reference/troubleshooting.md, docs/reference/glossary.md, docs/get-started/window.md, docs/workspaces.md, crates/lumap-app/src/editor/panels/output_pill.rs]
depends: []
added: 2026-12-22
---
The switch on the output pill, the live bar and the command palette say **Practice wall** (`crates/lumap-app/src/editor/panels/output_pill.rs`, `show_mode.rs`, `command_palette.rs`). Guide pages still say **Wall Sim** or *Simulated wall*: `docs/get-started/wall-sim.md`, `docs/perform/go-live.md`, `docs/reference/shortcuts.md`, `docs/reference/troubleshooting.md`, `docs/reference/glossary.md`, `docs/get-started/window.md`, `docs/workspaces.md`. A reader looks for a button that is not there. (`docs/get-started/top-bar.md` is corrected by the newcomer pages' second reading; the what's-new page for 0.13 is history and keeps the old word.)

What to do: one name everywhere a person reads it. Say Practice wall, keep "wall sim" only as a search word in the palette and in the glossary as the old name. Check the page's file name and its place in `docs/nav.json` still make sense (a page may keep its address; its title should use the screen's word). Also a comment in `crates/lumap-app/src/editor/panels/mod.rs` about the top bar still says Wall Sim.

Then `cargo xtask docs`, `cargo xtask check-docs`, `cargo xtask check-site-docs`, and commit the generated pages with the Markdown.

Proof: no page under docs/ except the 0.13 what's-new page and the glossary's old-name line contains "Wall Sim"; the names check passes.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
