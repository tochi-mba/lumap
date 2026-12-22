# look-theatre-curtain: the curtain and its opening every three minutes

Written, not built or run. The first part of the to-do: the curtain itself, opening by the clock
on whatever is beneath. The dial with its spotlight, and the music opening it, are not in it (see
"Left on the to-do"). The arithmetic of the drawing was copied into a throwaway Python script and
looked at and measured there; that is not the Rust, and proves nothing about it.

## Files changed

- `crates/lumap-sources/src/generator/library/theatre_curtain.rs` (new): the drawing and its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm in `render`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::TheatreCurtain`, `theatre_curtain`
  in a file. An added variant: no old file holds it, so no `SCHEMA_VERSION` bump. An older lumap
  cannot read a show that uses it, as with every look added before.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Party, label.
- `crates/lumap-core/src/looks.rs`: one `Look`, last of the Party group.
- `crates/lumap-core/src/looks_tests.rs`: 59 to 60. `crates/lumap-core/src/project/tests.rs`:
  `ALL.len()` 63 to 64 (the brief does not name this one; it fails without it).
- `crates/lumap-render/tests/theatre_curtain.rs` (new): the look over another picture.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No other `match` on `GeneratorKind` in the workspace is without a `_` arm: `category` and `label`
are the only two. `flashes_per_second` needs no arm (see below).

Counts that go stale and are not mine to change: "fifty-nine" looks, and the pattern count
`xtask/src/docs.rs` compares the docs with (now 64).

## Tests written

`cargo nextest run -p lumap-sources generator::library::theatre_curtain`:
- `shut_it_covers_all_of_the_surface_and_hides_what_is_beneath`
- `open_the_middle_is_clear_and_the_cloth_hangs_at_the_sides` (wall, door, square, shelf, tile)
- `how_far_it_opens_runs_from_not_at_all_to_all_the_way`
- `it_opens_and_closes_slowly_and_comes_round_shut`
- `it_is_never_white_and_its_folds_are_dark_between` (every channel under 240, mean under half)
- `the_velvet_is_red_and_the_fringe_gold`
- `the_same_moment_draws_the_same_picture_and_a_beat_is_a_swell_not_a_flash`
- `no_place_brightens_more_than_three_times_a_second_at_the_fastest_speed`

`cargo nextest run -p lumap-render --test theatre_curtain`:
- `open_the_middle_is_the_picture_beneath_and_shut_none_of_it_shows`

`cargo nextest run -p lumap-app the_theatre_curtain_goes_on_the_chosen_surface`:
- `the_theatre_curtain_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

### The four safety checks

1. Rises. The folds never travel: they stir 0.15 of a fold each way, under half a fold in all, at
   0.28 radians a second (0.45 Hz at speed 10, the most any address allows), so a place sees at
   most two rises a turn. The halves do not squeeze their folds past a place as they part: the
   edge draws back over cloth that closes up by at most one fold. The bulge is one rise a pass.
   In the Python copy the worst place rose 3 times in a second by a tenth of full light, at speed
   10; counting rises of a twentieth, with a beat, it was 4. A beat lifts the light by 8 %.
2. White. The brightest any part can be is 0.85 x 1.08 = 0.918 of full (234), with a white tint.
3. Easing. Opening and closing are smooth and take 10 s at speed 1, 1 s at speed 10. It is shut at
   both ends of its three minutes.
4. Tests that loop over every look or kind, read one by one:
   - `looks_tests.rs`: unique name, has a look, label is the look's name, plain id. It is not in
     the list of looks that move with the music, because it is not switched on.
   - `project/dial_tests.rs`: it has no dial, so the list of three is unchanged. `flashing.rs`: no
     rate of its own, so any speed is kept.
   - `generator/mod.rs`: `every_generator_is_deterministic_and_consistent` wants every pixel opaque
     at 1.25 s: it is shut then, on purpose. Red is nought when the tint's red is nought, the gold
     too. Quiet draws as `render_sized` does (only `beat_hit` is read). It takes any shape.
   - `flash_tests.rs`: at speed 10, 3 s is 30 s of it, which holds one opening. In the Python copy
     no place flashed more than once a second.
   - `wall_tests.rs`: seams at 12 s (while it opens) and 20 s: the change across is that on either
     side. 256 x 256 when nothing says where it is shown.
   - `parity_all_content.rs`: drawn shut at 0 s, so opaque and not blank. It is not a Scene.
   - The app's `looks_tests.rs` loops over nothing; the new test there is this look's.

## To check by hand in the app

- Two surfaces in the same place, any look on the lower, Theatre curtain on the upper. Leave it
  three minutes: shut, open for a minute, shut. The lower look shows in the middle.
- The Library's tile: folds and fringe can be told apart. The picture is live, so it shows the
  curtain shut two minutes in three. "Half open" needs `look_preview` to pick a time (14.5 s
  is half open), in `panels/steps/content_previews.rs`, which another crew holds.
- Tint it blue and green: the cloth takes the tint and the fringe stays gold.

## To check on the real rig

- On a door from three metres: do the folds read as cloth, and the red as red and not pink?
- On dark furniture, whether the red is seen at all.
- Whether anyone finds the sway or the bulge busy at speed 1.
- With a phone's slow motion: no flicker at the leading edge as it opens.

## Least sure of

- Nothing here was compiled. Likeliest to be refused: the type of `[0, 1, 2].map(|i: usize| ...)`,
  and `hang` against clippy's hundred lines.
- The alpha is written after `Canvas::paint`, as `Canvas` gives one alpha to the whole picture.
  Half-covered edge pixels are dark, so the leading edge may show a thin dark line. No other
  look here leaves part of its picture clear, so the graphics card's drawing of it against the
  reference is worth a look: `parity_all_content` only sees it shut.
- `Look::apply` replaces what a surface showed. "Put it on top of another look" therefore needs a
  second surface, which one press does not make.
- A look runs on the show's clock, not from when it is put on, so it may be open when it appears.
- The render test assumes `SourceSet::poll_at` polls there and then after `SourceSet::open`.
- The category (Party) was my choice; the to-do names none.
- What it costs is not measured. Every cosine is once a column; a pixel takes a few smooth steps.

## Left on the to-do

- **Music opening it. The to-do's way is not safe.** It says the bass can open the curtain.
  `PulseFollower::hear` (`crates/lumap-session/src/pulse.rs`) gives a pulse of nought in the very
  frame the level falls under 0.01, and a listened song's `bass` steps from bar to bar, so a
  curtain that followed it would cut from shut to open, and could do so over and over in a sparse
  song. A look is a pure function of the time and the pulse and cannot ease that. It needs
  something that remembers (`GeneratorSource` in `generator/mod.rs`, or an eased "music is
  playing" part in `AudioPulse`). Until then "Move with the music" only lifts the light on a beat
  and the look comes with it off. Then: `audio_reactive: true`, and the name in
  `the_party_looks_place_generators_that_move_with_the_music`.
- **The dial.** `hang` takes how far it opens; nothing hands it a dial, because `helpers.rs` is
  not this crew's to edit. What it needs:
  - `generator/library/mod.rs`: `pub(super) mod theatre_curtain;`, and `hang` made
    `pub(in crate::generator)`.
  - `generator/helpers.rs`, `render_tuned`: `(GeneratorKind::TheatreCurtain, Tuning { dial: Some(_), .. }) => super::library::theatre_curtain::hang(t, Canvas::new(width, height), color, f64::from(pulse.clamped().beat_hit), kind.dial().map_or(0.8, |d| d.value(tuning.dial) / 100.0)),`
  - `project/generators.rs`, `dial`: `Self::TheatreCurtain => Some(Dial { label: "How far it opens", range: (0.0, 100.0), default: 0.8, whole: true }),`
  - `project/dial_tests.rs`: the kind in the list of looks with a dial.
- **The spotlight and the pair of shoes** at the dial's far end: they need the dial.
- Speed limits of its own (0.3 to 2): every look shares one speed slider, 0 to 4.
- The tile's half-open picture, the time a frame takes, renders at door, shelf and square looked
  at from the real program, docs, changelog.

False or out of date in the to-do: the bass as a safe way to open it (above); "its picture is the
curtain half open" (the tile runs on the clock).

## Line for the looks page

**Theatre curtain**: red velvet with gold fringe that draws aside for a minute in every three and shows whatever is on the surface beneath it.
