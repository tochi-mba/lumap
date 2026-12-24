---
id: roomfx-glass-lagoon-guide-and-tryout
title: Glass Lagoon in the guide: its section, its words, its try-out card and a short film
status: open
priority: 3
area: docs
files: [docs/design/room-effects.md, docs/terms.json, crates/lumap-session/examples/room_fx_sheets/main.rs]
depends: [roomfx-glass-lagoon-core]
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

Each piece of Glass Lagoon brings its own lines to the guide, the terms and the changelog, or the docs checks fail. This task is what is left after them:
- A section in `docs/design/room-effects.md` that a newcomer can follow: what it is, how to put it up, what the four settings do (once they exist), what it needs (a scan; the camera only for the reactions), and what it will not do (it does not know which way is level except down in the projector's picture; two projectors show the same world side by side, not one world across both).
- One honest paragraph on light and people: beam dimming and the live camera reaction are what keep light off somebody; the effect is slow and dim by design, and it is not a promise of safety.
- A try-out card in `tryout/` for the real rig: glass reads as glass from across the room; the water line looks level; the tour never jumps; nobody is lit in the face when they walk in; it is still pleasant after twenty minutes; it runs beside music.
- Pictures for the guide from the stage rooms, and a film of one tour for the site's page of things, made by the example that draws the contact sheets, never by hand.
- The lumap-show skill's list of effects (`.claude/skills/lumap-show/references/project-format.md`), which nothing checks.

Then `cargo xtask docs`, `check-docs`, `check-site-docs`, and the generated pages committed with the Markdown.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
