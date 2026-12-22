---
id: look-web-in-the-corner
title: New look: Web in the corner, spun thread by thread across a real corner
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Build it on one surface first. The spinner that lives in the room's corners and hums with the
music uses the same web.

Pitch: A spider spins a web across the corner of the real frame, one thread at a time.

The moment: On the bass the whole web trembles, and the spider runs to the middle to see what it
caught.

How it works: Anchor threads fix to the surface's two real edges, then spokes, then the spiral,
over two minutes, always growing from where the spider is. Finished, it sways, and towards dawn
beads of dew gather and glint. After ten minutes it is taken down and the next corner is used.
With music the threads shake with `beat_hit`. With none a breeze moves them.

Settings: who spins (a spider, or only a bead of light for people who hate spiders; default
spider, the dial); how fast (0.5 to 4, default 1); thread tint (default silver blue); Move with
the music (on).

Built from: a baked layer holding the moment each pixel of thread is spun, `off_line` to make it,
the hour part for dew.

Hard part: threads are the thinnest thing here. Draw them two pixels wide in the drawing, use few
of them (5 spokes and 9 turns in the corner), and keep it off surfaces the scan marks soft,
through `thin()` in `autoshow/looks.rs`.

Done when: a test shows threads start on the two edges and never appear ahead of the spider;
renders at 10 s, 60 s and done.

Cost: light. A comparison per pixel in one corner, plus one spider.

Size: small. Wow: 4.

Also asked for as "The Weaver" (creatures 3d), to fold in:

Pitch: A bead-bodied spinner builds a web across a real corner of your room, strand by strand, and
the web hums with the music.

The moment: You walk through the beam, your shadow tears the web, and it comes out from behind the
frame, looks at the hole, and mends it.

How it works: The web hangs from real points: corners, ledge ends and frame edges. Spokes first,
then the spiral, 3 to 4 pixel threads, about five minutes in all. Each thread moves like a plucked
string: long ones swing to the bass, short ones shiver to the treble, and a beat is a pluck. The
spinner is a round bead with six fine legs by default, since many people dislike spiders. It walks
only on its threads or on real edges and waits hidden in the corner when the web is done. A
person's shadow cuts the threads it crosses. At dawn drops of dew hang on the web; during the day
the threads fall slack and by dusk it starts again somewhere else. A moth from *The Moth You Never
See* that blunders in is shaken loose, never eaten. With no scan it uses a corner of the surface.
With no camera nothing tears it.

Hard part: thin lines in a soft part of the picture turn to fog. Choose the corner by `blur_px`,
and widen threads where the projector is soft, as the relief contours already do.

Walking away: right from everywhere on one wall. Keep every thread on one depth, since a thread
across a depth step breaks within a few centimetres.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

Not built: grep for the title's words in `crates/` finds nothing.

Where it lives. A look is three things. The kind: a new `GeneratorKind` in
`crates/lumap-core/src/project/source_types.rs`, with its label, category, dial and cycle in
`crates/lumap-core/src/project/generators.rs`. The shelf entry: one `Look` in `LOOKS` in
`crates/lumap-core/src/looks.rs` (name, tint, speed, blend, `audio_reactive`, blurb), and the
words the search finds it by in `crates/lumap-core/src/looks/occasions.rs`. The drawing: a new
file in `crates/lumap-sources/src/generator/` (`mod.rs` there is 924 lines, so not in it), at
the size `native_size` gives the kind.

On a real bedroom wall. In one top corner of a door or a frame, a web about 40 cm across: 5 spokes and 9 turns of thread, silver blue, each thread at least two pixels wide in the drawing so that it is a line and not fog at 3 m. The rest of the surface stays black.

How it starts and ends. It starts empty. Anchor threads come first, then spokes, then the spiral, over two minutes, always growing from where the spinner is. Finished, it sways. After ten minutes it is taken down and built again in the next corner, so it never stops by itself.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  "Nature", and through the Library's search box. The tile is called "Web in the corner". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): a finished web across one corner, with the spinner at its middle. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Who spins" (a spider, or a bead of light). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "A web is spun thread by thread across a corner. Best on a sharp, dark surface with a real corner."
- Likely mistakes, each with what happens: put on a soft or blurred surface the threads turn to fog: the automatic show already keeps it off those through `thin()` in `crates/lumap-core/src/autoshow/looks.rs`, and by hand the threads are widened instead; somebody who dislikes spiders turns the dial to the bead of light, and the blurb's hover says that this exists.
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
  covers the new kind and must pass at speed 10. The tremble on the bass moves threads; it does not brighten the whole web.
- No full white: thin threads and dew drops only; the surface is mostly black. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. The to-do expects "light": one comparison per pixel in one corner, plus one spinner.

Done looks like, besides the above: a test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks the tile by its name in the
Library, finds the look on the surface and takes it off with Undo; if it loops,
`no_look_jumps_where_its_loop_comes_round` in `generator/wall_tests.rs` holds for it; what
needs the real wall is a card in `tryout/`, never a claim.

Split when taken.
1. This change: the web on one surface, spun, swaying, taken down, dew by the hour.
2. "The Weaver" from the folded-in idea (the web hangs from real corners of the room, a shadow tears it and it is mended, a moth is shaken loose): a creature that needs the scan and a camera. Add it as a to-do of its own under "Creatures & 3D".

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

Note (2026-12-22, crew5): Decided 22 Dec (lead): it starts with a thread or two already drawn, never blank; a look that shows nothing for its first second reads as broken. Written and read but taken out of the batch: all_45_looks_render_end_to_end_through_source_set_and_scene fails on its blank first second. A builder starts from that failing test.
