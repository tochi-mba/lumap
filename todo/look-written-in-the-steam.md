---
id: look-written-in-the-steam
title: Written in the steam writes your own words, not only a heart, a smile and a flower
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/generator/library/written_in_the_steam.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-short-text]
added: 2026-12-15
---
## What is left (2026-12-22)

The first part is written: the look itself, drawing a heart, a smile and a flower, with its
drops, its returning mist and its dial (`docs/plans/untested/look-written-in-the-steam.md`; not
built or run when this was written). It cannot carry words, because no look can. Left:

1. `looks-short-text`: the text field, its address and its inspector field, called "Words" here.
2. A single-line alphabet drawn by hand in `generator/library/written_in_the_steam.rs` or beside
   it: 26 letters and ten digits as short curves, as `drawings` holds the three pictures now.
   `plan` already writes any list of strokes in order at the speed of a hand.
3. The words wrapped to the surface, and refused with the sentence below once a stroke would be
   thinner than 4 projector pixels; letters it lacks are left out and named. No words: as now.
4. Its blurb then says "Type the words in its settings", which it must not say before.
5. With music each letter begins on a beat. A look is told how hard the beat hits now, not when
   the beats fall, so this needs a way to hear the beats; today only the bead of water swells.
6. The try-out card, the still for the guide (`docs/images/looks/written-in-the-steam.png`, from
   the ignored test `render_look_previews`), its line in the looks page, and the measured cost.

## The whole idea

Pitch: The panel is fogged glass, and an invisible finger writes a message on it.

The moment: The finger stops after the first name. It draws a heart. Then it writes yours.

How it works: A soft pale mist fills the surface to its real edges. Letters appear stroke by
stroke at the speed of a hand, as clear dark lines, with a bead of water at the finger. Drops
gather at the bottom of strokes and run down, cutting thin trails. The mist creeps back over a few
minutes and the message is written again. With music each letter begins on a beat. With no text
set it draws hearts, a smile and a flower.

Settings: words (`text`, up to 40 letters, default none, which draws hearts); how fast the mist
returns (1 to 15 minutes, default 4, the dial); mist tint (default cool white); Move with the
music (off).

Built from: a `text` field as `SourceKind::Room` has, a baked layer holding when each stroke pixel
is drawn, strokes like `digit_strokes` in `timepiece/mod.rs` with a small alphabet of our own.

Hard part: there is no single-line alphabet in the repository, and revealing a normal font from
left to right looks fake. Draw one by hand: 26 letters and ten digits as short curves, accents
later. Long messages shrink, so wrap to the surface and refuse more text once strokes would fall
under 4 projector pixels.

Done when: a test shows letters appear in writing order and nothing clears before the finger
arrives; "Sam + Alex" is read from across the room by someone not told.

Cost: light. A still mist, a comparison per pixel, and a few drops.

Size: medium. Wow: 5.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

Not built: grep for the title's words in `crates/` finds nothing. It needs the text field of `looks-short-text` first (a look cannot carry words today: `SourceKind::Generator` has no text), though `depends` does not name it.

Where it lives. A look is three things. The kind: a new `GeneratorKind` in
`crates/lumap-core/src/project/source_types.rs`, with its label, category, dial and cycle in
`crates/lumap-core/src/project/generators.rs`. The shelf entry: one `Look` in `LOOKS` in
`crates/lumap-core/src/looks.rs` (name, tint, speed, blend, `audio_reactive`, blurb), and the
words the search finds it by in `crates/lumap-core/src/looks/occasions.rs`. The drawing: a new
file in `crates/lumap-sources/src/generator/` (`mod.rs` there is 924 lines, so not in it), at
the size `native_size` gives the kind.

On a real bedroom wall. A panel or a mirror-sized surface filled to its real edges with a soft pale mist, held low (about a third of full light, because it covers the whole surface). A finger nobody has writes "Sam + Alex" in clear dark strokes at the speed of a hand, with a bead of water at the fingertip, and drops run down from the strokes. Strokes are never thinner than 4 projector pixels.

How it starts and ends. It starts as plain mist. The words are written stroke by stroke; with no words it draws hearts, a smile and a flower. Over a few minutes (the dial) the mist creeps back and it is written again. It has no end.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  "Romance", and through the Library's search box. The tile is called "Written in the steam". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): fogged glass with a heart half drawn. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Mist comes back after" (1 to 15 minutes). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "A finger nobody has writes your message on fogged glass. Type the words in its settings."
- Likely mistakes, each with what happens: the words go in a field labelled "Words" under the look's name (up to 40 letters); text too long to stay readable is refused with "That is too long to read on this surface. Try fewer words."; letters the hand-drawn alphabet lacks (accents, signs) are left out and the field says which; empty is fine and draws hearts. The words are saved in the show file, so anyone given the file can read them.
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
  covers the new kind and must pass at speed 10. Nothing flashes: strokes appear slowly and the mist returns over minutes.
- No full white: the mist is the bright part and covers the surface, so hold it well under full white, as said above. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. The to-do expects "light": a still mist, one comparison per pixel, a few drops.

Done looks like, besides the above: a test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks the tile by its name in the
Library, finds the look on the surface and takes it off with Undo; if it loops,
`no_look_jumps_where_its_loop_comes_round` in `generator/wall_tests.rs` holds for it; what
needs the real wall is a card in `tryout/`, never a claim.

Split when taken.
1. `looks-short-text`: the text field, its address and its inspector field.
2. The single-line alphabet (26 letters and ten digits as short curves) with the test that letters appear in writing order.
3. This look, using both.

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

Note (2026-12-22, crew 5): Written 2026-12-22, not built or run: see docs/plans/untested/look-written-in-the-steam.md
