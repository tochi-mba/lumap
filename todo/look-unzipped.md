---
id: look-unzipped
title: New look: Unzipped, a zip runs along a real edge and light pours out
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-session/src/room/light_fx.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---

One zip, two sizes: a door first, then the longest real edge of the room.

Pitch: A zip runs down the middle of the door, the two sides curl back, and there is daylight
inside.

The moment: It gets stuck halfway. It jiggles, backs up a little, tries again, and goes.

How it works: The door is lit as plain cloth, with large teeth down the middle. The pull slides
down, and behind it the sides peel apart in a smooth V with a shaded rolled edge. Inside is a
bright even sky, or the look on the surface underneath when *Inside* is set to clear. Then it zips
itself up. On a wide shape the zip runs sideways. With music each beat pulls it one notch; with
none it takes eight seconds, a pause, and eight back.

Settings: inside (sky, gold, clear; default sky, the dial); speed (0.3 to 2, default 1); cloth
tint (default denim blue); Move with the music (off).

Built from: the clear parts, the relief part for the rolled edge, the beat count.

Hard part: the opening is a depth trick if it looks like a room. Keep it one flat bright field so
it holds from every seat. Teeth must be 4 % of the short side or they blur into a line.

Done when: a test shows the teeth are joined below the pull and parted above it; renders at four
points, one of them stuck.

Cost: light to medium. Cloth and teeth are baked; only the opening's edge is shaded.

Size: medium. Wow: 5.

Also asked for as "The wall unzips" (room fx), to fold in:

Pitch: A zip pull as big as your hand runs up the longest real edge in the room, the teeth part
behind it, and light from the other side pours out.

The moment: It turns the real corner of the door frame without stopping. Then something inside
pulls it shut.

How it works: The path is the best long joined edge. Pairs of teeth sit on it; behind the pull
they part up to 40 px, with a bright rim on each flap. Inside is warm light with dust in it, a
night sky, or a pair of eyes that look out and duck. Holding a trigger pulls it, with a tick in
the hand at every few teeth. Otherwise it opens a little on a bar, or about once a minute. The gap
is narrow and what is inside is flat light, so it holds up from every seat. It does not need
people. No scan: it runs up the edge of the largest mapped surface.

Hard part: Teeth are fine detail. Space them 15 projector px apart and 9 wide, and double both
where `blur_px` says the projector is soft. Fit a smooth curve to the path, or the teeth wobble
with the pixels.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

Not built: grep for the title's words in `crates/` finds nothing.

Where it lives. A look is three things. The kind: a new `GeneratorKind` in
`crates/lumap-core/src/project/source_types.rs`, with its label, category, dial and cycle in
`crates/lumap-core/src/project/generators.rs`. The shelf entry: one `Look` in `LOOKS` in
`crates/lumap-core/src/looks.rs` (name, tint, speed, blend, `audio_reactive`, blurb), and the
words the search finds it by in `crates/lumap-core/src/looks/occasions.rs`. The drawing: a new
file in `crates/lumap-sources/src/generator/` (`mod.rs` there is 924 lines, so not in it), at
the size `native_size` gives the kind. `crates/lumap-vision/src/trace.rs` and `crates/lumap-session/src/room/light_fx.rs` in the front matter are for the room-wide zip along a real edge, not for the first change.

On a real bedroom wall. On a door 80 cm wide: denim-blue cloth, and teeth down the middle that are 4 % of the short side each (about 3 cm), so they read as teeth from 3 m. Behind the pull the two sides peel back in a V with a rolled, shaded edge, and inside is one flat field of sky.

How it starts and ends. It starts closed. The pull runs down in eight seconds, sticks once on the way, waits, and zips shut in eight more; closed is where the loop comes round, so nothing jumps. With "Move with the music" on, each beat pulls it one notch instead.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  "Illusions", and through the Library's search box. The tile is called "Unzipped". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): the cloth half open with sky inside. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Inside" (sky, gold, clear). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "A zip runs down the middle and daylight comes out. Best on a door or a tall panel."
- Likely mistakes, each with what happens: on a wide surface the zip runs sideways by itself; on a projector the scan marks soft, the teeth are drawn at double size so they do not blur into a line; "Inside: clear" on a surface with nothing under it shows black, and the dial's hover says so.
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
  covers the new kind and must pass at speed 10. A beat moves the pull one notch; it never switches the whole opening on and off.
- No full white: the sky inside is the largest bright part; hold it under full white (a light blue, not white) and keep it flat. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. The to-do expects "light to medium": cloth and teeth are baked, only the edge of the opening is shaded each frame.

Done looks like, besides the above: a test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks the tile by its name in the
Library, finds the look on the surface and takes it off with Undo; if it loops,
`no_look_jumps_where_its_loop_comes_round` in `generator/wall_tests.rs` holds for it; what
needs the real wall is a card in `tryout/`, never a claim.

Split when taken.
1. This change: the zip on one surface.
2. "The wall unzips" from the folded-in idea (the zip runs along the longest real edge of the room, turns a corner, is pulled with a controller's trigger): a room effect under "Room FX". Add it as a to-do of its own.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-unzipped.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
