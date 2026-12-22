---
id: look-who-lives-in-the-wardrobe
title: New look: Who lives in the wardrobe, its front cut away and small people inside on your time
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The front of the wardrobe is cut away and small people are living inside it, on your time.

The moment: Put music on and every floor dances, except the man downstairs, who bangs on his
ceiling with a broom.

How it works: The surface divides into rooms by its shape: one column of four for a door, two rows
of five for a wide front. Each room is a lit box with two or three pieces of furniture and one
resident in silhouette. The hour decides who is cooking, reading, bathing or asleep, and which
lamps are out. At three in the morning one window is lit and a cat walks the roof. With music the
residents bob on the beat and the broom goes up on every fourth. With no music they just live.

Settings: time of day (follow the clock, or held at one hour; default follow, the dial); lamp tint
(default warm); speed (0.5 to 2, default 1); Move with the music (on).

Built from: the hour part, `hash` for who lives where, `Canvas::around` for figures, the beat
count.

Hard part: it is a lot of drawing. Ship four rooms and four people first and add more later.
Figures must be about 25 projector pixels tall or they turn to mush, so never more than ten rooms.

Done when: with the clock held at 08:00, 20:00 and 03:00 three renders are plainly different; a
test shows an empty room is never lit.

Cost: light to medium. Rooms are baked and redrawn only when a lamp changes; only the figures are
drawn each frame.

Size: large. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

Not built: grep for the title's words in `crates/` finds nothing.

Where it lives. A look is three things. The kind: a new `GeneratorKind` in
`crates/lumap-core/src/project/source_types.rs`, with its label, category, dial and cycle in
`crates/lumap-core/src/project/generators.rs`. The shelf entry: one `Look` in `LOOKS` in
`crates/lumap-core/src/looks.rs` (name, tint, speed, blend, `audio_reactive`, blurb), and the
words the search finds it by in `crates/lumap-core/src/looks/occasions.rs`. The drawing: a new
file in `crates/lumap-sources/src/generator/` (`mod.rs` there is 924 lines, so not in it), at
the size `native_size` gives the kind.

On a real bedroom wall. On a wardrobe door, one column of four rooms; on a wide front, two rows of five. Each room is a small lit box with two or three pieces of furniture and one person in silhouette about 25 projector pixels tall, which is the least that still reads as a person at 3 m. Never more than ten rooms.

How it starts and ends. It starts as the house is at this hour: who is up, which lamps are on. It has no end; it follows the clock all day. A lamp goes on or off by fading over half a second, one at a time.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  the one that holds "Night windows", and through the Library's search box. The tile is called "Who lives in the wardrobe". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): the cut-away front in the evening, most lamps on. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Time of day" (follow the clock, or held at one hour). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "Small people live inside it on your time. Best on a wardrobe, a door or a wide cupboard front."
- Likely mistakes, each with what happens: on a small or soft surface the people turn to mush, so fewer, larger rooms are drawn; with the dial held at an hour the house stops following the clock, and the dial's words say which hour it is held at.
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
  covers the new kind and must pass at speed 10. Lamps change one at a time with a fade; on a beat the people bob, the lamps do not blink.
- No full white: warm lamp light inside small rooms, with dark walls between; no room is drawn at full white. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. The to-do expects "light to medium": rooms are baked and redrawn only when a lamp changes.

Done looks like, besides the above: a test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks the tile by its name in the
Library, finds the look on the surface and takes it off with Undo; if it loops,
`no_look_jumps_where_its_loop_comes_round` in `generator/wall_tests.rs` holds for it; what
needs the real wall is a card in `tryout/`, never a claim.

Split when taken.
The to-do says large, so three changes:
1. Rooms, furniture, lamps by the hour and four still residents; the renders at 08:00, 20:00 and 03:00; the test that an empty room is never lit.
2. The residents move, bob on the beat, and the broom goes up on every fourth.
3. More rooms and people, and the cat on the roof at three in the morning.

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

Note (2026-12-22, worktree-agent-ad2401a19f4f70db4): Written 2026-12-22, not built or run: see docs/plans/untested/look-who-lives-in-the-wardrobe.md
