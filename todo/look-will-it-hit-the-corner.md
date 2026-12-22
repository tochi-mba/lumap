---
id: look-will-it-hit-the-corner
title: New look: Will it hit the corner?, a badge that bounces inside the door's real edges
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: A smiling badge bounces round inside the door's real edges, and nobody can stop watching
for the corner.

The moment: It goes exactly into the corner, and the whole room shouts.

How it works: The badge moves in straight lines and bounces off the surface's true edges, changing
colour each time. The path is chosen with whole numbers so it does hit a corner, dead on, once
every few minutes, with several near misses before it. When it hits, light runs out along both
real edges from that corner and confetti falls. Its face follows the action: it looks where it is
going and winces on a near miss. With music it blinks on the beat. With none it needs nothing.

Settings: minutes between corners (1 to 10, default 4, the dial); speed (0.5 to 2, default 1);
first colour (default signal green); Move with the music (off).

Built from: one shape drawn with `Canvas::around`, the border measure of `EdgeChase`, the petals
of `seasonal.rs` as confetti.

Hard part: the corner of the mapped surface must be the corner of the real door, so this shows up
a careless fit. Keep the badge a hair inside, and have the blurb say to line the corners up first.

Done when: a test shows the badge touches a corner to within half a pixel at the set time for
square, tall and wide shapes, and never leaves the surface.

Cost: next to nothing. One badge.

Size: small. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

Not built: grep for the title's words in `crates/` finds nothing.

Where it lives. A look is three things. The kind: a new `GeneratorKind` in
`crates/lumap-core/src/project/source_types.rs`, with its label, category, dial and cycle in
`crates/lumap-core/src/project/generators.rs`. The shelf entry: one `Look` in `LOOKS` in
`crates/lumap-core/src/looks.rs` (name, tint, speed, blend, `audio_reactive`, blurb), and the
words the search finds it by in `crates/lumap-core/src/looks/occasions.rs`. The drawing: a new
file in `crates/lumap-sources/src/generator/` (`mod.rs` there is 924 lines, so not in it), at
the size `native_size` gives the kind.

On a real bedroom wall. On a door: one smiling badge about a hand wide that moves in straight lines and bounces off the door's real edges, changing colour at each bounce. The rest of the door is black, so the eye stays on the badge.

How it starts and ends. It starts moving from the middle. Every few minutes (the dial) it goes exactly into a corner; light then runs out along both edges from that corner and confetti falls for a few seconds, and it carries on. It has no end.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  "Party", and through the Library's search box. The tile is called "Will it hit the corner?". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): the badge just short of a corner, wincing. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Minutes between corners" (1 to 10). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "A badge bounces round inside the edges. Line the corners up first: it will hit one."
- Likely mistakes, each with what happens: a surface whose corners are not on the real corners shows the miss, so the badge stays a hair inside and the blurb says to line the corners up; on a very narrow surface it would bounce many times a second, so its speed is held down there.
- During a show it is content like any other look: it draws only inside its surface, puts no
  editor UI on the projector, and blackout covers it at once.
- The tile is a button named by the look, the dial a slider named by its own words, both
  reached with Tab; nothing is told by colour alone.
- Phone remote: nothing new.
- Words to update: its line in `docs/design/looks.md`, the count of looks there and in
  `site/index.html` ("59 looks" today), `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- Flashes: `no_generator_flashes_more_than_three_times_a_second_at_any_speed` in
  `crates/lumap-sources/src/generator/flash_tests.rs` runs over `GeneratorKind::ALL`, so it
  covers the new kind and must pass at speed 10. A colour change at each bounce is a change of one small badge, but hold the bounces under three a second on narrow surfaces anyway. The light along the edges at a corner hit runs once and fades.
- No full white: the badge is in colour (signal green first), the confetti is small, and the edge light is a thin line. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. Next to nothing: one badge.

Done looks like, besides the above: a test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks the tile by its name in the
Library, finds the look on the surface and takes it off with Undo; if it loops,
`no_look_jumps_where_its_loop_comes_round` in `generator/wall_tests.rs` holds for it; what
needs the real wall is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-ac1168f2dacf8f0fb): Written 2026-12-22, not built or run: see docs/plans/untested/look-will-it-hit-the-corner.md
