---
id: wall-fonts-to-choose
title: Choose the letters on your clocks and panels: five free typefaces for the wall
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/banner/layout.rs, NOTICE.md, installer/build.ps1, installer/lumap.iss, crates/lumap-core/src/style_pack.rs, docs/design/style-packs.md]
depends: []
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

## Why

Today every word lumap puts on a wall is set in Inter, and nobody can choose (nearly all wall text goes through one function, `banner::font()` in `crates/lumap-sources/src/banner/layout.rs`). The look people call Frutiger Aero is half typography: a warm, open sans, often lower case, with a soft glow. Its famous typefaces (Frutiger, Segoe UI, Myriad, Lucida Grande) are commercial and are neither shipped nor named in the app.

## What a person sees

Wherever a wall thing has words (clocks with figures, notifications, device status, now playing, widgets, the companion's bubble), its settings gain **Letters**, a list where every entry is drawn in its own face:
- *Inter* (as today, the default)
- *Hind*: the closest free face to the classic 2000s look; use this for the aero style
- *Selawik*: clean and wide, good for headings and clocks
- *Nunito*: round and friendly
- *Exo 2*: the techy face of the era
- *Open Sans*: when other alphabets are needed

A style pack can bring its face with it (the new aero pack brings Hind), and a person can still change it on one piece. Letters a face does not have fall back to Inter, never to an empty box.

lumap's own windows keep their look: this is for the wall only (decision D8).

## What it takes

- The font files under the fonts folder, all SIL Open Font License 1.1, taken unchanged from their makers' own repositories: Hind (Indian Type Foundry), Selawik (Microsoft: never subset or rename it, its name is reserved), Nunito (set its weight axis: it opens at weight 200), Exo 2, Open Sans. About 1.4 MB together. Each one's licence and copyright text goes into `NOTICE.md`, and the installer already copies that file (`installer/build.ps1`, `installer/lumap.iss`): check that the lines still cover it. Nothing fails today if a font ships without its licence, so add a check: every font file in the folder is named in NOTICE.md with a licence.
- A `font` choice stored by name on what holds words, optional with Inter as the default, so old shows open unchanged; a parameter address so cues and undo work. This is the show file's format and the installer: built and tested with real runs, never only written.
- `banner::font()` takes the choice; its about ten callers pass it; a fallback to Inter for a missing glyph (this must agree with the to-do every-alphabet-and-emoji).
- The guide: a short section in `docs/design/style-packs.md` or beside it, and the names in the terms list.
- If the fonts cannot be fetched in a build session (the network may not allow their hosts), the session asks the owner; nobody commits a font from an unknown place.

## Done looks like

A clock on the wall in Hind, saved, reopened, still in Hind; a notification with a letter Hind lacks shows it in Inter; the installer's smoke test finds NOTICE.md with all six licences; the new check fails when a font is added without one.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
