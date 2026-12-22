---
id: docs-refresh-look-previews
title: Refresh the README look previews and demo renders after the true-black looks rework
status: open
priority: 3
area: render
files: [README.md, crates/lumap-sources/src/generator/looks.rs]
depends: []
added: 2026-12-14
---

The pictures in docs/images/looks/, docs/images/generators.png, docs/images/left.png and docs/images/right.png still show the looks and the alignment grid as they were before audit-looks-pureblack-aspect-seams: grey backgrounds behind outlines and stars, the old bright water, the single-colour aurora, and the grid circle stretched into an oval.

Run `cargo test -p lumap-sources -- --ignored render_look_previews` (it writes a preview for every scene, illusion and the new candle as well as the fourteen README shows: keep the ones README uses, or add rows for the rest), and render the demo and tests/golden/cases/generators.lumap.toml again with `lumap render` the way README made them. Commit the PNGs.

Done looks like: every preview README shows matches what the look throws today, and the grid circle in left.png and right.png is round.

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
