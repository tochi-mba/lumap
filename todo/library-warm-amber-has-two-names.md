---
id: library-warm-amber-has-two-names
title: Library: Warm amber and Candle glow make a new copy each time and never show as on
status: open
priority: 2
area: library
files: []
depends: []
added: 2026-12-22
---
Read from the code 2026-12-22, not run. put_kind in crates/lumap-app/src/editor/panels/steps/content.rs looks for a source whose id is the preset's name ('Warm amber'), but Project::fresh_id leaves spaces out, so the source is called 'Warmamber': it is never found again, every press adds another one ('Warmamber-2'), and source_to_tile in steps/library_menu.rs never says the tile is on. White, Daylight and Last Light have ids without spaces and are right. Done: a UI test that puts Warm amber on two surfaces one after the other has one source, and its tile says it is on; a show that already has 'Warmamber' uses that one.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
