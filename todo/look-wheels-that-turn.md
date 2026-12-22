---
id: look-wheels-that-turn
title: New look: Wheels that turn when you look away
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: A panel of still wheels that all slowly turn, except the one you are looking at.

The moment: You say "it's a video", someone holds a phone to the wall, and nothing in it is
moving.

How it works: Rings of four steps (black, dark grey, white, light grey) in that order make the
edge of your sight see rotation; neighbouring rings run opposite ways. The shape picks how many
wheels: six down a door, two on a box. The picture is truly still. Only its contrast fades slowly
out and back each minute, which makes the effect fresh. Music does not touch it.

Settings: wheel size (8 to 40 cm on a door, default 20, the dial); tint of the light steps
(default warm, turning blue every other ring); minutes between fades (1 to 5, default 1, through
speed).

Built from: the recipe in `any-angle.md` 2.1, `generator/illusions.rs`. Give it its own
`native_size` of 512, since it is drawn once.

Hard part: the steps must land as four clearly different greys on a real wall. Choose them in
light, not in byte values, and check with a photo that the order survives.

Done when: a test reads the four levels back in order round a ring; two frames a second apart are
the same bytes while the contrast holds.

Cost: next to nothing. One drawing, then a held frame, as speed 0 does in
`GeneratorSource::frame`.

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

On a real bedroom wall. Six wheels down a door, two on a box, each 20 cm across: rings of four grey steps that the edge of the eye sees turning. From 3 m the wheels beside the one you look at seem to creep. It is a still picture.

How it starts and ends. It is simply there. Nothing moves; once a minute its contrast fades slowly out and back, which makes the effect fresh. It has no end. Two frames a second apart are the same bytes while the contrast holds.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  "Illusions", and through the Library's search box. The tile is called "Wheels that turn". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): a panel of ringed wheels in four greys. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Wheel size" (8 to 40 cm on a door). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "Still wheels that seem to turn until you look straight at them. Film it: the film stands still."
- Likely mistakes, each with what happens: wheels set too small or seen from too far show no turning, so the dial starts at 20 cm; "Move with the music" does nothing for this look, so leave the box out for it or say so on its hover, and check how the still looks handle that today.
- During a show it is content like any other look: it draws only inside its surface, puts no
  editor UI on the projector, and blackout covers it at once.
- The tile is a button named by the look, the dial a slider named by its own words, both
  reached with Tab; nothing is told by colour alone.
- Phone remote: nothing new. A phone held up to the wall shows nothing moving, which is the point of the look.
- Words to update: its line in `docs/design/looks.md`, the count of looks there and in
  `site/index.html` ("59 looks" today), `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- Flashes: `no_generator_flashes_more_than_three_times_a_second_at_any_speed` in
  `crates/lumap-sources/src/generator/flash_tests.rs` runs over `GeneratorKind::ALL`, so it
  covers the new kind and must pass at speed 10. It is still, so there is nothing to flash; the one-minute fade is far slower than the limit.
- No full white: choose the four steps in light, as the to-do says, and hold the lightest step under full white. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. Next to nothing: one drawing at 512, then a held frame.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-abdb289aca0ff3091): Written 2026-12-22, not built or run: see docs/plans/untested/look-wheels-that-turn.md
