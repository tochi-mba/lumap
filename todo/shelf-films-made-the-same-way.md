---
id: shelf-films-made-the-same-way
title: The Shelf: every film and picture is made by lumap on the same practice room, never in somebody's bedroom
status: open
priority: 2
area: site
files: [crates/lumap-session/examples/room_fx_sheets/main.rs, xtask/src/main.rs]
depends: [make-your-own-one-door]
added: 2026-12-22
---
Owner 2026-12-22: 'a page with a bunch of lumap stuff, like library stuff and extra room fx, on our GitHub Pages site: a place where people can go and download something for their lumap. In the future I hope to allow people to upload their own things. Everything will have its own page and description and video. Think of everything, all UI/UX.' And: 'even games, apps etc.' It is called the Shelf here (the app's word for a row of tiles; the owner can rename it). Standing rule: it costs nothing, so it is static pages on GitHub Pages, files on this repository's Releases and checks on GitHub Actions; no server, no paid host, no accounts of our own. A page of things is only as good as its films, and films shot in real rooms are uneven, show where people live and cannot be remade when a thing changes. So: `cargo xtask shelf-film <id>` (or a `lumap` command it calls) renders the thing itself, headless, on one standard practice room (the Wall Sim room: a wall, a door, a shelf, a lamp, a person walking through, a short piece of the included music), and writes poster.jpg and clip.mp4 beside thing.toml. The example crates/lumap-session/examples/room_fx_sheets/main.rs already films room effects with `--film <seconds>`; build on it for every kind. Games and Wall apps are filmed by a scripted player (a recorded run of inputs kept beside the thing), so the film shows it being played. Rules: 6 to 12 s that loop cleanly, 1280x720, no sound, at most about 1.5 MB a clip and 80 KB a poster (the site must stay far under GitHub Pages' 1 GB), the same camera and the same light for every thing so they can be compared; the film is checked by the same flash rule as the thing (no more than three flashes a second) and a thing that flashes is marked. No person's face, room or name is ever in a film. A maker's own film from a real room may be added later as a second film, marked 'Filmed by the maker', only with their tick that nobody in it objects. UI/UX: for the maker, one button in lumap, 'Make its film', shows the film before anything is sent anywhere; for the visitor, every card and page looks made by one hand. Done: the command films one thing of each kind that exists; a test renders a two-second film of a built-in room effect and checks size, length, frame count and the flash rule; check-shelf fails when a film is older than its thing.toml's version.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a445ca7a5b82b6dbc): Written 2026-12-22, not built or run: see docs/plans/untested/shelf-films-made-the-same-way.md

Note (2026-12-22, worktree-agent-a445ca7a5b82b6dbc): Second reading 2026-12-22: examples/shelf_film/flash.rs is a second copy of the flash count in lumap-sources/src/generator/flash_tests.rs. When made-things-stay-safe lands its one flash limiter, delete that copy and call the limiter's own count, so a film is judged by the rule the wall is held to. A look drawn at a tall photograph's own size (size_for in generator/mod.rs) is stretched over the whole wall in its film: show it at its own shape before those are filmed.
