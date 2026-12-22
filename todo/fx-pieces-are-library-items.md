---
id: fx-pieces-are-library-items
title: What we draw for an effect is also in the Library by itself
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/camera.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-sources/Cargo.toml]
depends: [roomfx-glass-lagoon-core]
added: 2026-12-22
---
The owner's rule, 2026-12-22: 'make sure any assets we make for fx gets added to the library built in'. Whatever is drawn new for an effect (a room effect, a game, a creature) is also offered by itself as a built-in Library item, so a person can put the piece on one surface without the whole effect.

First case: Glass Lagoon. Its pieces become built-in items: Lagoon water (the level line, caustics, rays), Glass bubbles, Lagoon sky (ribbons and the sun glow), Dew meadow (grass and dew), each in the effect's five palettes, each with a tile picture drawn from the piece itself, each found by 'aero', 'frutiger aero', 'glossy', 'bubbles', 'aqua', each holding the same light rules as the effect (peak, flashes counted over two whole tours at 30 and 60 pictures a second, no marching stripes, no saturated red). The effect's builder writes each piece so it can be drawn alone (a size, a time, a palette, its own small state, no room).

The one thing to settle in code: looks are drawn in lumap-sources and room effects in lumap-vision, and lumap-sources does not depend on lumap-vision today (both depend only on lumap-core). Either lumap-sources takes lumap-vision as a dependency (no cycle today; vision is pure) or the pieces live where both can reach. Choose once, for every effect after this one.

The rule for later work: a change that draws something new for an effect says in its plan which pieces it adds to the Library, or why a piece makes no sense alone. Wind Tunnel and the crews' effects are checked against this when they land (a note on each, not a rewrite now).

The other half of the owner's wish is its mirror, on roomfx-glass-lagoon-core: the new effect itself reuses nothing that is already in the Library.

Done looks like: typing 'aero' in the Library shows Glass Lagoon, its four pieces, the style pack and nothing unrelated; each piece goes on one surface with one press; a UI test drives that; the flash test loop includes the four.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
