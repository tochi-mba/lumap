---
id: wall-apps-a-third-kind
title: Wall apps: a third kind in the Library, beside room effects and games
status: open
priority: 1
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-app/src/editor/panels/steps/borrow_colour_ui.rs, docs/design/library.md]
depends: []
added: 2026-12-22
---
Owner's idea 2026-12-22. A room effect plays by itself, a game has a goal; a thing you use with your hands and no goal is neither. Wanted: a kind called Wall apps (the name is settled: D10) in the Library, with its own tile row, filter and words; hand paint (the hand pen, crates/lumap-session/src/room/hand_pen.rs) and Borrow a Colour move into it. Done: the Library shows three kinds, each existing thing is in exactly one, the guide has a page, and a UI test opens an app from its tile.

Where it lives (checked 2026-12-22): the Library is in Design. Its filter pills are made in
`filters` in crates/lumap-app/src/editor/panels/steps/content_features.rs over `Filter` in
content.rs: All, Looks, Widgets, Room FX, Creatures & 3D, Project Media, Light, Set up. There is
no Games pill: games are in the Interactive workspace
(crates/lumap-app/src/editor/panels/steps/game.rs), not in the Library. Tiles are the `Tile`
enum in content.rs: hand paint is `Tile::Paint(PaintInput)` ("Paint drawn on the wall with a
light, a hand, or a controller", put on by `apply_paint_effect` in steps/room.rs) and Borrow a
Colour is `Tile::BorrowColour` with its card in borrow_colour_ui.rs. Library UI tests:
crates/lumap-app/src/editor/ui_tests/content_tests.rs and library_menu_tests.rs. Guide:
docs/design/library.md.

One thing to settle before building:
- "beside room effects and games": the Library has room effects but not games. So either Wall
  apps is a new pill in the Library (apps are put on a surface like content), or it is a new
  card in Interactive beside the games (apps are started and stopped like a game). The owner
  decides; the other app to-dos (`app-endless-canvas`, `app-kit-for-developers`,
  `app-make-your-own-in-a-sentence`, `app-share-and-install`) read as "started like a game".
- Hand paint in the Library is the Paint tile above; the pen itself is
  crates/lumap-session/src/room/hand_pen.rs, as the first paragraph says. `light-try-a-paint`
  (see your wall in a new paint colour) is another thing and stays under *Light*.

UI/UX (for the Library pill; move the same words if it goes to Interactive):
- A pill **Wall apps** after *Room FX*. Under *All* a section header "Wall apps" with one line:
  "Things you use on the wall with your hands, a controller or your phone."
- A tile for each app with its name and a moving picture, and a small tag saying what it needs
  in words: "Needs a camera", "Works with a phone".
- One click starts it on the selected surface, or on the whole projector when it needs that; the
  tile then reads "On" and a second click, or Escape, ends it. Ending keeps what was made (a
  drawing is saved with the show) and says so: "Your drawing is kept in this show."
- Missing things are said on the tile before the click, with the fix: "Needs a camera. Set one
  up in Rig." No dead clicks.
- Empty: the section is never empty (two apps move in), but with a search that finds nothing:
  "No app by that name."
- A live show: an app can be put on from a cue like other content; the Library's own UI never
  reaches the projector; blackout works over any app.
- Every tile has an accessible name ("Paint with your hand, wall app, needs a camera"); pills
  and tiles are reachable by keyboard; "On" is a word, not a colour.
- Phone remote: where it lists what can be started, apps are a group of their own with the same
  name.
- Each existing thing is in exactly one kind: a test walks every `Tile` and fails on one that is
  in two or in none.
- Old shows are untouched: this moves tiles, not content.
- Guide: a page docs/design/wall-apps.md added to docs/nav.json, docs/design/library.md updated,
  "Wall app" in docs/terms.json; CHANGELOG under Added.

Done looks like: a UI test opens the Library, presses *Wall apps*, sees the two tiles and no
look or room effect, starts one from its tile by name and ends it with Escape; the test that
every tile has one kind; `cargo xtask check-site-docs` passes with the new page.

Size: one change (a pill, a section, two tiles moved, a page). It does not build any new app.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Library audit 2026-12-22: the Library has no 'kind' in its data. A new kind needs a Tile variant, a Filter value, a pill and a section branch, and about seven matches on Tile::Room | Tile::Paint change (steps/content.rs 75, 112, 613; steps/content_features.rs 718). Games are not in the Library at all; they have their own launcher (steps/game.rs 228). So first make one shared shelf table that the Library and the game launcher both read (kind, name, picture, what it needs: camera, hands, controllers, sound), then add Wall apps as its third kind; decide with the owner whether games also show in the Library or stay in their launcher with a link.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C18): light-try-a-paint is a paint-colour preview, not hand paint; it stays where it is. Say here where tools, widgets, lights, media treatments and face masks sit among the kinds. The saved form of make-your-own-one-door is the one file form for every made thing (pets and masks included); app-share-and-install holds the one refusal list.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the kind is called 'Wall apps'; '(owner may rename)' removed.
