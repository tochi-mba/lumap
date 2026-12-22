---
id: library-glass-lagoon-style
title: An aero style in the Library: a style pack, looks in its colours, and the words that find them
status: open
priority: 2
area: library
files: [crates/lumap-core/src/style_pack.rs, crates/lumap-sources/src/style_pack.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/looks/occasions.rs, docs/design/style-packs.md]
depends: []
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

## What a person sees

Typing "aero", "frutiger aero", "glossy", "2000s", "aqua" or "bubbles" in the Library's search finds a family of things that belong together:
1. The room effect **Glass Lagoon** (its own task).
2. A tenth **style pack**, *Glass Lagoon*: sky blue, deep blue, leaf green and white, with the soft glow the packs already have. It recolours clocks, notifications, device status, now playing and the widgets like any other pack. Once wall-fonts-to-choose has landed it also brings its typeface.
3. Three or four **looks** made from generators that exist, in the same colours: the water caustics in *Clear Day* blue, a slow sky gradient with bokeh, bubbles rising on one surface. Each says in its blurb, in plain words, what it is. Do not rebuild the northern lights here (the to-do looks-fire-water-and-sky repairs them) and do not redraw crew work that is waiting to land (koi under the table, a cloud of its own, lava lamp).
4. Later, with their own tasks: a clock face on a glossy glass plate, glossy text for the short-text look, a pack on the Shelf.

## How

- Search words in `OCCASIONS` (`crates/lumap-core/src/looks/occasions.rs`): a few lines; nothing fails if they are forgotten, so a test asserts that "aero" finds the effect, the pack and each look.
- The pack beside the nine in `crates/lumap-core/src/style_pack.rs` (follow the commit that added packs); `docs/design/style-packs.md` says "9 style packs" and the docs check counts it, as it counts looks.
- A pack only recolours light that is already drawn (`crates/lumap-sources/src/style_pack.rs`): gloss on a plate is new drawing and is not in this task.
- The Library has no style tag or pack of items. Do not invent one here: the Shelf tasks will. The search words are the family for now.

## Done looks like

Searching "aero" shows the effect, the pack and the looks and nothing unrelated; the pack on a clock and a notification reads as the same family as the room effect beside it; the counts in the guide are right and the docs checks pass.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Changed 2026-12-22 after the owner's rule 'any assets we make for fx gets added to the library built in': the looks of this family are Glass Lagoon's own pieces (to-do fx-pieces-are-library-items), NOT recolours of generators that exist. This task is now the style pack, its search words and the guide lines only.
