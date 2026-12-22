---
id: look-under-the-wallpaper
title: New look: Something under the wallpaper, a lump that runs about beneath it
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fx/nature.rs, crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Three brainstormers had this idea. Build it on one surface first; the room-wide one, which
squeezes past the real door frame, is a setting of the same thing.

Pitch: The door is papered, and a lump the size of a mouse is running about underneath.

The moment: The song stops and so does the lump. It waits, then makes a dash for the edge.

How it works: A striped or leafy paper covers the surface. A round bump moves beneath, pushing the
pattern apart and carrying its own shading, so it reads as real from anywhere. It scurries between
hiding places, stops to breathe, and runs round the light switch, whose place is the hole the user
cut in the mask. With music it runs on beats and freezes in the gaps. With none it naps and has a
run every ten seconds or so. Late at night there are two.

Settings: how big the lump is (3 to 12 cm on a door, default 6, the dial); paper tint (default
sage and cream); speed (0.5 to 2, default 1); Move with the music (on).

Built from: a baked paper layer, the relief part, `configure_project` to read `Surface::masks`,
the beat count.

Hard part: on a bare wall the paper has to stop somewhere. It suits a door, a panel or a wardrobe
side with real edges; on an open wall let it end as a torn patch that fades, and say so in the
blurb.

Done when: a test shows the path never enters a mask hole or leaves the surface; a render shows
stripes bending round the bump and straight elsewhere.

Cost: light. The paper is read back and only the disc round the lump is worked out again.

Size: small. Wow: 5.

Also asked for as "Under the Wallpaper" (creatures 3d), to fold in:

Pitch: A lump the size of a grapefruit is travelling about underneath your wall.

The moment: It goes under the light switch, and the plate lifts and settles again as it passes.
Nobody ever finds out what it is. The second thing: the creases it leaves behind take a minute to
smooth out.

How it works: One rounded bump, 3 cm high and 50 to 90 pixels across, with a steeper front, a few
wrinkles and a pool three times its width. It is bright on the lamp's side and black on the other,
which is all the eye needs to see a swelling. It moves in bursts, sniffing at corners, follows the
seams of the room, and cannot cross a depth step, so it goes round the door frame rather than over
it. Beats give it hiccups. When a person's shadow or hand covers it, it flattens and squirts out
sideways, at a speed that could really have got it there. Mote stalks it if Mote is up. After
midnight it settles in a corner and only rises and falls. With no scan it roams one surface and
stays inside its edges. With no lamp pinned the light comes from the upper left.

Hard part: the pool must not look like a torch beam following a ball. Keep it dim (about a quarter
of full light), ragged at the edge, and let only the lump's crest be bright.

Walking away: 3 cm deep, so it holds as far round as you can see the wall.

Also asked for as "Lump under the wallpaper" (room fx), to fold in:

Pitch: A lump the size of a cat runs about under the surface of your wall, squeezes past the door
frame, and lies flat when it thinks you have noticed.

The moment: It gets stuck at the light switch, wriggles, and pops through.

How it works: The lump is a small hill lit from one side: a bright crescent, a few creases
trailing behind it, everything else black. Real edges are where the paper is nailed down, so it
runs between them, keeping its distance, and stretches thin to pass a narrow gap. Shading is right
from every seat. On a loud bar a second lump chases it. People: it freezes when the room moves;
1.5 s late reads as listening first. No camera: it freezes when it likes. No scan: it has the
whole wall.

Hard part: Light cannot darken the far side, so the hill can read as a glowing ball. Keep the
crescent thin, let the creases do the work, and judge it on a photo of the wall before adding
behaviour.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

Not built: grep for the title's words in `crates/` finds nothing.

Where it lives. A look is three things. The kind: a new `GeneratorKind` in
`crates/lumap-core/src/project/source_types.rs`, with its label, category, dial and cycle in
`crates/lumap-core/src/project/generators.rs`. The shelf entry: one `Look` in `LOOKS` in
`crates/lumap-core/src/looks.rs` (name, tint, speed, blend, `audio_reactive`, blurb), and the
words the search finds it by in `crates/lumap-core/src/looks/occasions.rs`. The drawing: a new
file in `crates/lumap-sources/src/generator/` (`mod.rs` there is 924 lines, so not in it), at
the size `native_size` gives the kind. The files in the front matter under `crates/lumap-vision/src/room_fields/` and `room_fx/` are for the room-wide version, not for the first change.

On a real bedroom wall. On a door or a wardrobe side about 80 cm wide, seen from 3 m: stripes or leaves about 4 cm wide in sage and cream, held dim (about half light) so that the lump shows, and one round bump 6 cm across with a lit side and a dark side that bends the stripes as it goes. On a bare wall with no real edges it is a torn patch of paper that fades at its rim.

How it starts and ends. The paper is there at once and still. After a moment the lump comes out from an edge. It has no end of its own: it naps and runs for as long as the look is up, and its loop has no jump. It goes when the look is taken off the surface or a cue fades it, like any look.

UI/UX.
- Where a person finds it: Design workspace, Library tab, under "Looks" in the category
  "Illusions", and through the Library's search box. The tile is called "Under the wallpaper". Its picture is
  the moving preview the Library draws for every look (`look_preview` in
  `crates/lumap-app/src/editor/panels/steps/content_previews.rs`): striped paper with one shaded bump pushing the stripes apart. The still for
  the guide comes from the ignored test `render_look_previews` (`docs/images/looks/<kind>.png`).
- One click on the tile puts it on the chosen surface, the status line says which, and Undo
  takes it off again, as for every other look. Nothing here is destructive, so nothing asks.
- Settings are in the look's inspector
  (`crates/lumap-app/src/editor/panels/source_settings.rs`) under the names the app already
  uses, "Speed", "Tint" and "Move with the music", and the look's one dial under its own name:
  "Lump size" (3 to 12 cm on a door; where lumap does not know the surface's real size, the same range as a share of its short side). A look has one dial today, so every setting named above must be one of those four.
  The expert's way in is the same values over OSC (`/source/<id>/speed`, `/source/<id>/dial`),
  in a cue, or on a controller.
- The blurb, one plain line: "Something is running about under the paper. Best on a door, a panel or a wardrobe side."
- Likely mistakes, each with what happens: put on a bare wall, the paper ends as a torn patch (the blurb says where it suits); with no hole cut in the mask, the lump runs everywhere, which is fine; with no music playing and "Move with the music" on, it runs every ten seconds by its own clock.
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
  covers the new kind and must pass at speed 10. The lump freezing and dashing on beats is movement, not a change of the whole picture; keep it so.
- No full white: the paper is held at about half light and only the lump's crest is bright, a few centimetres wide. It lights only its own surface, never the room beyond it.
- Cost: 8 ms a frame is the target with this look on one surface of a 1920x1080 projector.
  Measure it with the ignored test `generator_costs` in `generator/mod.rs` (release build; it
  prints the ms of every kind) and write the number in the hand-back.
  `no_generator_costs_many_times_what_the_others_do` must stay green. The to-do expects "light": the paper is baked and only the disc round the lump is worked out again.

Done looks like, besides the above: a test in
`crates/lumap-app/src/editor/ui_tests/looks_tests.rs` clicks the tile by its name in the
Library, finds the look on the surface and takes it off with Undo; if it loops,
`no_look_jumps_where_its_loop_comes_round` in `generator/wall_tests.rs` holds for it; what
needs the real wall is a card in `tryout/`, never a claim.

Split when taken.
1. This change: the look on one surface (paper, one lump, its path inside the surface, beats).
2. The path keeps out of holes cut in the surface's masks (`Surface::masks`, through `configure_project`), with the test named under "Done when".
3. The room-wide version from the two folded-in ideas (it follows real edges, squeezes past the door frame, flattens under a shadow, a second lump on a loud bar): a room effect under "Room FX", with a camera. Add it as a to-do of its own; it does not belong in the look.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-under-the-wallpaper.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew5): Written 2026-12-22, not built or run: see docs/plans/untested/look-under-the-wallpaper.md

Note (2026-12-22, crew5): What is left here is part 2 of 'Split when taken' (the path keeps out of holes in the masks), dashing on the beat and stopping when the song stops, and the words. Part 3 is now its own task, room-lump-under-the-wallpaper.
