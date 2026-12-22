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
- `no_place_brightens_more_than_twice_a_second_at_the_fastest_speed` (the second reader's)

`cargo nextest run -p lumap-render --test theatre_curtain`:
- `open_the_middle_is_the_picture_beneath_and_shut_none_of_it_shows`

`cargo nextest run -p lumap-app the_theatre_curtain_goes_on_the_chosen_surface`:
- `the_theatre_curtain_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

### The four safety checks

As the writer left them. Points 1 and 2 are replaced by the second reading's, below.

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
  (The thin dark line this could leave down the edge: see the second reading.) No other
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
- **The dial.** `hang` takes how far it opens (`far`, 0 to 1); nothing hands it a dial. What it
  needs (rewritten by the third reader: the first text named `helpers.rs`, which nobody edits now,
  and handed `hang` the raw `beat_hit`, which would bring back the jump on each beat):
  - `generator/library/theatre_curtain.rs`: a `pub(super)` function beside `draw` that calls
    `hang(t, c, color, swell(pulse), far)`, with `far` from `GeneratorKind::dial`'s value over 100.
  - `generator/library/mod.rs`: its arm in `render_dialled`.
  - `project/generators.rs`, `dial`: `Self::TheatreCurtain => Some(Dial { label: "How far it opens", range: (0.0, 100.0), default: 0.8, whole: true }),`
  - `project/dial_tests.rs`: the kind in the list of looks with a dial.
  - Its rises counted while the dial is dragged with the curtain open: each step moves both edges.
- **The spotlight and the pair of shoes** at the dial's far end: they need the dial.
- Speed limits of its own (0.3 to 2): every look shares one speed slider, 0 to 4.
- The tile's half-open picture, the time a frame takes, renders at door, shelf and square looked
  at from the real program, docs, changelog.

False or out of date in the to-do: the bass as a safe way to open it (above); "its picture is the
curtain half open" (the tile runs on the clock).

## Line for the looks page

**Theatre curtain**: red velvet with gold fringe that draws aside for a minute in every three and shows whatever is on the surface beneath it.

## Second reading

By an agent that did not write it. Read, not built or run. `rustfmt` was run on the look's file
and `scripts/todo.py check` passes; nothing else.

**Fixed, all in `generator/library/theatre_curtain.rs` unless named:**
- The flash count (below): `SWAY_RATE` 0.28 to 0.14; new `GATHER` 0.3 (the folds closed up by a
  whole fold); new `ROLL` 0.92 (the leading edge went to black at both sides of its roll); `bulge`
  now goes across and back in the 90 s after it has closed, never while it moves (`WANDER` 45).
- The beat: `beat_hit` is whole in the frame of the beat, so 8 % came in one frame. New `swell`
  brings it up from nothing over the first quarter of the beat (`beat_phase`); `SWELL` 0.08 to 0.05.
- The cloth's colour runs on for a pixel past its edge, where alpha is 0, so reading between
  pixels does not mix in black.
- The rise test counts light as `flash_tests.rs` does (its `light` is now `pub(super)`, its only
  change), over the whole three minutes at the real top speed, on a square, a wall and a door, with
  black and with full white on the surface beneath, with a beat, and allows 2, not 3.
- Two tests gave a pulse with `beat_phase` 0, which now lifts nothing: they give 0.25, and one
  checks that the frame of the beat itself is the still picture.

**The four checks**
1. FLASH. Top speed is 10: `params.rs` clamps the address there and `safe_speed` holds a kind with
   no rate of its own at 10. The app's own slider stops at 4. In a Python copy (not the Rust) what
   the writer left rose **4** times in a second by a tenth of full light over a bright picture, and
   3 times over black; the cause was fold, dark edge, bright roll, dark edge, then the picture
   beneath, one after the other as it opens, with sway and bulge on top. Now the worst place rises
   **2** times, over black or white, at 48x48, 72x40, 24x54 and 160x16, with or without a beat.
   Counting rises of a twentieth it is 2 without a beat; with one, 3 at a thousandth of the places
   of one shape, 2 elsewhere. Averaged over places as `flash_tests.rs` does it: at most 2.
   The beat finders report up to 195 a minute (live) and 210 (a listened song), and 300 can be set
   by hand; `pulse.rs` answers at most three beats a second (`BEAT_GAP_LEAST`). Each lifts the light
   by under 4 %, as a swell.
   Opening at speed 10 uncovers a bright look beneath in 1 s: at each place a single rise, the edge
   easing across. Acceptable. What the look beneath does in the gap is its own to answer for.
2. WHITE. 0.85 x 1.05 = 0.893 of full, 228 of 255, with a white tint; the test asserts under 240,
   and a mean under half.
3. EASING. Opening, closing and the bulge are smooth steps; it is shut at both ends of its round
   and the bulge is gone there too. The sway does not repeat in 180 s and does not need to: it runs on `t`.
4. LOOPS. `every_generator_is_deterministic_and_consistent` (opaque at 1.25 s, alpha 128 and no red
   for that tint: shut then), `silence_draws_every_look_as_it_always_has`, `wall_tests` seams at 12
   and 20 s, `flash_tests`, `parity_all_content` (drawn shut), `looks_tests` and `flashing.rs` were
   read against it. The opaque one holds only because it looks at 1.25 s.

**The clear middle.** A frame's alpha is straight. `software.rs` (`draw_surface`) and
`surface.wgsl` both multiply colour by alpha, then `Normal` puts it over what is there, and neither
treats a look as opaque; `gpu_draw.rs` has the matching blend. So clear is right and the colours
do not fringe. No test asks the graphics card for the curtain open.
**What a person must do to see anything through the gap:** make a second surface in the same place,
put the other look on it, and keep it below the curtain in the order. Putting the curtain on a
surface takes away what that surface showed (`Look::apply`), so with one surface the gap is black.

**Category.** Party is not counted by any test: no "Party (" in `crates/`; only "Romance (2)" is
pinned. The new render test uses the APIs as its neighbours do and needs no new dependency.

**Changed to look at:** the bright edges mean the gap no longer shows as a dark line while it is shut;
the halves slide aside more than they bunch up; the sway is half as fast, so at speed 1 it may
look nearly still. All three were the price of the flash count.

**Likeliest to be refused by a build:** the `[black, white]` pattern over `iter_mut` in the rise
test, and the UI test's click if the Party group is not on screen.

More than thirty lines of this are the second reader's own logic (`swell`, `bulge`, the roll, the rise
test): a third agent should read them.

Verdict: ready for the proving lane, once that third reading is done.

## Third reading

By an agent that wrote none of it. Read, not built or run. `rustfmt --check` and
`scripts/todo.py check` pass; the numbers are from a new Python copy of the drawing (dither, bytes
and alpha as in the Rust), not from the Rust.

**As a compiler.** Nothing found that a build should refuse. `flash_tests` is a private module of
`generator`, so `crate::generator::flash_tests` is in reach of `library/`, and `pub(super)` makes
`light` visible in all of `generator`. The `[black, white]` pattern over `iter_mut().enumerate()`
is an ordinary borrow of the two halves of `&mut [Vec<f64>; 2]`. `contains(j)` is written as
`flash_tests.rs` writes it. `hang` is 73 lines to clippy's 100. The render test's calls and types
match `SourceSet`, `Scene` and `software`; `poll_at` does poll there and then.

**Flash, counted again.** Speeds 10 and -10 (and 1 to 8), five shapes, over black, half grey and
full white, a white tint, each with the sway at four places in its turn: it runs on `t`, not on the
three minutes, so every round opens at another place in the sway, and the Rust test sees the first
round only.
- No music, or real beats at three a second: at most **2** rises of a tenth of full light in any
  second, at every place.
- A hostile pulse (whole and nothing on alternate frames, random, square waves; `beat_phase`
  jumping both ways): at most **3**, at about one place in two thousand. Never 4. So the promise of two in
  the file's heading is for beats as `pulse.rs` sends them; three is the most anything can make.
- One frame of any pulse moves a place by 0.081 of full light at most, under a tenth: `swell` can
  step when `beat_phase` jumps, but the step alone is never a rise.
- Across the seam at 180 s no byte moves by more than 1. The brightest byte is 228. The largest
  mean is 96 of 255.

**The rise test is not empty.** In the copy, with the test's own shapes and beat, it counts 2 as
written; 3 with `ROLL` 0, with `GATHER` 1 or with `SWAY` 1; 4 with `SWELL` 0.4; and 4 with the
writer's roll, gather and sway together: each of those fails it. `SWAY_RATE` 0.28 by itself still
counts 2 and passes.

**The UI test.** `design_library` unfolds every category and `click` scrolls to the tile, so the
Party group being off screen does not matter; it clicks "Theatre curtain" as the test above it
clicks "Night windows". `ALL` (64) and `LOOKS` (60) agree with their pins. `docs/design/looks.md`,
`docs/design/media.md` and `site/index.html` still say 59 looks and 63 patterns: the lane's.

**Changed**
- This file: how to add the dial (above); a beat lifts the light by under 4 %, not 3 % at most
  (3.6 % at a tempo of 300 set by hand).
- The to-do's note named `helpers.rs` for the dial: now `render_dialled`.

**For whoever owns the words.** The blurb is the to-do's own ("Put it on top of another look"), so it
is left. Pressed on a surface that shows another look it replaces that look, and the gap is black:
"Give it a surface of its own, over another look's" would be true.

No code and no test was changed. The branch lacks two later commits of `crew5/base`; they
merge without conflict.

Verdict: ready for the proving lane.
