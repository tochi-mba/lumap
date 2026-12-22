---
id: wall-apps-a-third-kind
title: Wall apps: a third kind in the Library, beside room effects and games
status: open
priority: 1
area: library
files: [crates/lumap-core/src/library.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_drop.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-app/src/editor/panels/steps/content_widgets.rs, crates/lumap-app/src/editor/panels/steps/bundled_library.rs, crates/lumap-app/src/editor/panels/steps/borrow_colour_ui.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/steps/game.rs, docs/design/library.md]
depends: []
added: 2026-12-22
---
Owner's idea 2026-12-22. A room effect plays by itself, a game has a goal; a thing you use with your hands and no goal is neither. Wanted: a kind called Wall apps (the name is settled: D10) in the Library, with its own tile row, filter and words. Hand paint (its pen is crates/lumap-session/src/room/hand_pen.rs) and Borrow a Colour are in it. `light-try-a-paint` (see your wall in a new paint colour) is another thing and stays under *Light*.

Written, not proved: the shared list, crates/lumap-core/src/library.rs. `library::all()` is every
built-in thing once, `library::of(Kind)` one shelf of it; an `Item` says its `kind`, `name`,
`line`, `needs` (it cannot do without) and `better_with`. Kinds: Looks, Widgets, Room FX, Wall
apps, Creatures & 3D, Project Media, Light, Set up, Games. The three ways to paint and Borrow a
Colour are the Wall apps. Tools ("Kind: tool" in the to-dos) go under Set up, lights under Light,
treatments of a person's own photo or film under Project Media. Face masks have no built-in thing
yet: the change that brings the first one adds its kind. Nothing on screen reads the list yet.

What is left: the screens read it.
- The Library panel. Each `Tile` that is built in answers with its `library::Item`, and the tile
  rows, names and hints come from the list. Delete what it replaces: `FIXED`, `label` and `blurb`
  of `WidgetPreset` (content_widgets.rs), `CURATED` (bundled_library.rs), the names in
  `PATTERNS` and `SOLID_PRESETS` (content.rs; their colours stay), and the names written in
  content.rs, content_drop.rs, screens_picker.rs and in `library_section` and
  `apply_paint_effect` (room.rs). Keep the words a search finds today; some lines in the list
  are plainer than today's hints, so look for UI tests that name the old ones.
- `Filter` gets Wall apps, and the pills in `filters` (content_features.rs) take their words from
  `Kind::label`. Paint leaves the Room FX section, Borrow a Colour and its card leave Light.
- The game launcher (steps/game.rs) takes its tiles from `library::of(Kind::Game)`.
- The phone remote, where it lists what can be started, groups by `Kind`.
- The Shelf (`shelf-a-page-of-things-to-get`) uses the same words for its kinds.

To settle first: is Wall apps a pill in the Library (put on a surface like content; what this
to-do assumes), or a card in Interactive beside the games (started and stopped like a game)? The
other app to-dos (`app-endless-canvas`, `app-kit-for-developers`,
`app-make-your-own-in-a-sentence`, `app-share-and-install`) read as "started like a game". The
list serves either.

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
- Empty: the section is never empty (four things move in), but with a search that finds nothing:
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

Done looks like: a UI test opens the Library, presses *Wall apps*, sees its four tiles (three ways to paint, Borrow a Colour) and no
look or room effect, starts one from its tile by name and ends it with Escape; the test that
every tile has one kind; `cargo xtask check-site-docs` passes with the new page.

Size: one change (the rows read the list, a pill, a section, two things moved, a page). It does not build any new app.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Library audit 2026-12-22: the Library has no 'kind' in its data. A new kind needs a Tile variant, a Filter value, a pill and a section branch, and about seven matches on Tile::Room | Tile::Paint change (steps/content.rs 75, 112, 613; steps/content_features.rs 718). Games are not in the Library at all; they have their own launcher (steps/game.rs 228). So first make one shared shelf table that the Library and the game launcher both read (kind, name, picture, what it needs: camera, hands, controllers, sound), then add Wall apps as its third kind; decide with the owner whether games also show in the Library or stay in their launcher with a link.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C18): light-try-a-paint is a paint-colour preview, not hand paint; it stays where it is. Say here where tools, widgets, lights, media treatments and face masks sit among the kinds. The saved form of make-your-own-one-door is the one file form for every made thing (pets and masks included); app-share-and-install holds the one refusal list.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the kind is called 'Wall apps'; '(owner may rename)' removed.

Note (2026-12-22, worktree-agent-a0d3ff7621dda363b): Written 2026-12-22, not built or run: see docs/plans/untested/wall-apps-a-third-kind.md
