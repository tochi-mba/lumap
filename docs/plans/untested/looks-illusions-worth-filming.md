# looks-illusions-worth-filming: Stepping feet, rebuilt

Written 2026-12-22, **not built or run**. No cargo command was run. The drawing was tried as a
throwaway Python copy, to choose the colours, look at the picture and count the rises of light.
That copy is not the Rust and is no proof of it.

This is light on people, a dangerous kind by the page beside this one: it needs a second reader
before the lane builds it.

## What changed for a person

Before: two blocks slid up white stripes, once every 8.6 s. The to-do asks for one of the three
looks that scored 1 to be rebuilt first; this is the first it names. Reading it showed why it
was weak: a block was 1.7 pairs of stripes long, so its two ends met opposite stripes and the
steps blurred; and the "light" block gave two thirds of a white stripe's light and the "dark" one
a third, so neither hid as the illusion needs.

Now: an orange block as light as a lit stripe and an indigo one nearly as dark as a dark stripe,
each exactly two pairs long. They seem to take turns like feet. After 14 s the stripes fade away
over 1.5 s and the feet are seen gliding side by side on black, for 5 s; then the stripes come
back and they walk again. Couples follow one another, up a door or a square and to the right along
a wide wall, the same size on all of them.

## Safety, and what it costs

**The old look broke the rule, and only with "Move with the music" on.** The song dims such a
look by up to three tenths on any frame, and half of this one was near white. Counted at the
points of a small picture, rises of a tenth in the worst second, at speeds 1, 3, 10 and -10 on three
shapes: with a pulse that flips on every picture 30, with one that flips about eight times a second
8 to 11. With no music it was at most 5 for a place an eighth of the picture across; that count is
strict (a rise of eight tenths spread over some frames counts more than once), so by the rule of
`flash_tests.rs` it was fine there.

**The new one, by the same count:** 3 at most at any point, 2 for a place, with no music, a pulse
that flips on every picture, one at eight times a second and a random one. Why, by how it is drawn:

- No colour gives more than 0.14 of full light. The song leaves at least 0.44 of that, so it can
  move a place by 0.08 at most, and a place going from dark to lit gains a tenth once, never twice.
- Couples of feet are 7 pairs apart and go 1.12 pairs a second: one passes a place every 0.63 s at
  speed 10, so two in any second. The stripes come back once a round, 2.2 s at speed 10. Two and
  one are three. A tint only takes light away.
- Its speed carries on from where it is when dragged (`Phase`), so a drag is never a cut. It has
  no dial.

**It is dimmer than it was.** Share of full light: a lit stripe 0.80 before and 0.14 now (about six
times less), the light foot 0.53 and 0.14, the dark foot 0.28 and 0.02 on the stripes (0.14 on the
black). Vivid colours were chosen because they look brighter than their light. It is the only way
inside the files this change may touch, because a look here is not told the music: it is only
handed a dimmed tint. "Left on the to-do" has the line that would let it be bright again.

It has no arm in `project/flashing.rs`, before or after.

## Files changed

- `crates/lumap-sources/src/generator/illusions/stepping_feet.rs`: new, the drawing.
- `crates/lumap-sources/src/generator/illusions/stepping_feet_tests.rs`: new, its tests.
- `crates/lumap-sources/src/generator/illusions.rs`: the `mod` line; the old arm is now one call.
- `todo/looks-illusions-worth-filming.md`: trimmed to this look. Six new to-dos for the rest:
  `looks-lilac-chaser-rebuilt`, `looks-waterfall-drift-rebuilt`, `looks-cafe-wall-more-cells`,
  `looks-barber-pole-a-pole`, `looks-infinite-shaft-has-depth`, `looks-spinning-column-has-depth`.

No kind, name or saved form changed: no schema bump.

## Tests written

`cargo nextest run -p lumap-sources generator::illusions::stepping_feet`

- `the_feet_never_leave_each_others_side_and_never_change_pace`
- `both_ends_of_a_foot_meet_the_same_kind_of_stripe`
- `one_foot_hides_on_the_lit_stripes_and_the_other_on_the_dark_ones`
- `the_stripes_go_and_come_back_softly_and_leave_the_feet_on_black`
- `the_feet_keep_their_shape_and_size_on_any_surface` (1:2, 1:1, 4:1 and 16:9)
- `nothing_in_it_is_near_white_or_bright_enough_for_the_music_to_flash`
- `no_place_rises_more_than_three_times_a_second_at_any_speed_with_any_music`
- `its_speed_dragged_from_end_to_end_in_a_second_does_not_flash`

The shared ones, by reading: `cargo nextest run -p lumap-sources generator::`

- `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: two feet and one return of the
  stripes a second at most.
- `no_look_jumps_where_its_loop_comes_round` (12 s, 20 s): the feet go by at one pace at both, and
  the stripes are still there at the first and gone at the second.
- `a_scene_from_a_tall_photograph_is_drawn_tall`: its size is still 256 by 256.
- `every_illusion_renders_and_honors_tint`: the orange foot has red 184 of 255 and is in view.
- `every_generator_is_deterministic_and_consistent`: drawn from the time alone; the feet move
  between 1.25 and 2.3 s; alpha and tint go through `Canvas::paint` as before.
- `silence_draws_every_look_as_it_always_has`, `a_picture_is_drawn_at_the_shape_it_is_asked_for`:
  nothing about how it is reached changed.
- `no_generator_costs_many_times_what_the_others_do`: two blocks and one stripe a pixel, no loop.
- `cargo nextest run -p lumap-render --test parity_all_content`: far more than 20 pixels lit; the
  GPU is given the finished picture, as with every look.

**Goldens and pinned pictures that change: none found.** `tests/golden/cases`, the render tests, the UI
tests and every `*_tests.rs` were searched for the kind, and `docs/images/looks` has no picture of it.

## To check by hand in the app

- `cargo test -p lumap-sources -- --ignored render_look_previews`, and look at `stepping-feet.png`.
- Library, Looks, "Stepping feet" on a door and on a wide wall: do they seem to take turns from
  across the room? Wait 14 s: is it plain, when the stripes go, that they never did?
- Turn "Move with the music" on with a loud song: a gentle breath, no flicker.
- `cargo test -p lumap-sources --release -- --ignored --nocapture generator_costs`: its line,
  before and after. Not measured here.

## To check on the real rig

- Is it bright enough to film? It gives about a sixth of the light it did.
- Is the indigo foot plain to see on the dark stripes, on a white wall and on a coloured one?
- Does the orange foot really melt into the lit stripes? That rests on the projector's own colours:
  if one foot seems to lead, its light is off. Set `ORANGE` in `stepping_feet.rs`.

## Least sure of

- Nothing was compiled. The likeliest complaints are clippy's in the test file, and
  `Range::contains` with a reference, written as `flash_tests.rs` writes it.
- The numbers the tests assert were met by the Python copy, including the 3 rises (4 fails) at
  speed 10 and in the drag: met exactly, with none to spare.
- How strong the illusion is at this size and pace was judged from still pictures, not a film.
- The rise count is measured on 24-pixel pictures. The reason above does not depend on the size.
- The new test file draws about 5,000 small pictures and works out their light; a few seconds in a
  debug build, not measured.
- A surface resized from tall to wide turns the way the feet walk in one step.
- "Amber" in the blurb is now a deep orange: real amber as light as the stripes looks brown.

## Left on the to-do

- **To let it be bright again**, in a file this change may not edit. In `render_live`
  (`crates/lumap-sources/src/generator/mod.rs`), before `let gain = pulse.pump();`:
  `if kind == GeneratorKind::SteppingFeet { return render_sized(kind, t, color, width, height); }`.
  Then the song never reaches it, what is left is two feet and one return of the stripes a second,
  and `LIT`, `ORANGE` and `INDIGO` can go up together, keeping the first two equal in light. The
  switch "Move with the music" would then do nothing for it, so it is the lead's choice.
- The same dip can flash every look drawn through `AudioPulse::pump` that has a large bright area.
  Easing the pulse once, before any look is told it, would settle that for all of them.
- The other six illusions, each now a to-do of its own.
- The pictures and the frame time, as above.

### Lines the lane must add

- `crates/lumap-core/src/looks.rs`, the blurb of "Stepping feet" (that file was outside this change;
  the old words are still nearly true, so nothing breaks meanwhile):
  `Two blocks that seem to take turns like feet, until the stripes fade and show they never did.`
- `docs/terms.json`, "Stepping feet": `A look. Two blocks that seem to take turns like feet, until the stripes fade and show they never did.`
- `CHANGELOG.md`: `Stepping feet now lets its stripes fade away, so you see that the feet were always side by side. Old shows show the new one.`
- `docs/design/looks.md` names it and needs no new name.

### Claims in the to-do that were not so

- `illusions.rs` was 408 lines, not 406.
- "No large area at full white: a rebuilt look is brighter in places": this one is dimmer.
- "8 ms at 1920x1080": a look on a surface is drawn at about 65,000 pixels
  (`size_for`), not at the size of the output.
- Missing from it: `looks/occasions.rs` names "Stepping feet" among the looks for children, so
  taking it off the shelf would have needed a change there too. The name stays, so nothing is due.
- The audit's notes file is not in the repository, as the to-do itself says, so its maths was not seen.

## Second reading 2026-12-22

By an agent that wrote none of it. Read: commit `edde5a27` whole, the to-do, this plan, and the
groundwork it uses (`canvas.rs`, `generator/mod.rs`, `flash_tests.rs`, `pulse.rs`, `phase.rs`,
`song_lock.rs`, `shape.rs`, `source_set.rs`, `flashing.rs`, `params.rs`). **No cargo command was
run and the Rust was not run.** Numbers marked *model* come from a second Python copy of the
drawing, written from the Rust for this reading; it is no proof of the Rust.

**SENT BACK.** At a steady shape the light is nearly within the rule. Two things are not:

1. **A surface reshaped while it shows flashes.** The number of stripe pairs is rounded from the
   surface's shape on every picture, and the whole look turns a quarter turn when the surface
   passes from tall to wide. Dragged from 1:1 to 1:4 in two seconds it is drawn anew 24 times.
   *Model*: up to 8 rises a second, over 3 at 62 % of the points (30 pictures a second), and 10 at
   76 % (60). The look it replaces did not do this: it always had 10 pairs, always upwards.
2. **The stripes are the pattern the guidance warns of.** At least 8 pairs (14 at 16:9, 32 at 4:1),
   over the whole picture, standing still for 14 s in every 22, black between. ITU-R BT.1702-3,
   Annex 1, Attachment 1: more than five pairs, standing still, over more than 40 % of the
   picture (25 % if they flash or reverse), counts when lit and dark differ by 20 cd/m2 or more.
   Its white is 200 cd/m2, so 20 is a tenth of full light. These differ by 0.139.

### 1. The numbers

`PAIR` 0.125 of the short side, `PACE` 1.12 pairs a second, `APART` 7 pairs, `ROUND` 22 s
(`stepping_feet.rs:31-46`); the count of pairs is `(long / PAIR).round()` (`:59`). Past 4:1 the
picture stays 4:1 and is stretched (`shape.rs:16`), so 32 pairs is the most.

| Surface | Pairs | One stripe, surface 1920 wide | One stripe, 300 wide |
|---|---|---|---|
| 1:1 | 8 | 120 px | 19 px |
| 16:9 | 14 | 69 px | 11 px |
| 4:1 | 32 | 30 px | 4.7 px |

Speed: the slider stops at 4 (`source_settings.rs`, "Animation speed"), the address at 10
(`params.rs:383`). The music never makes it faster: `SteppingFeet` has no `cycle()`, so
`SongLock::phase` gives back the plain phase, and a beat found in mid-song slides nothing.

Light: lit stripe 0.139, orange 0.138, indigo 0.022, black 0. The song's least (0.7 of the tint)
leaves 0.066 of the 0.139, a swing of 0.073: under a tenth by itself, as the header says.

By hand, for one point. Couples a second = 1.12 x speed / 7. Returns of the stripes a second =
speed / 22. In any one second there are at most (whole part of the rate) + 1 of each.

| Setting | Stripes a second | (a) Feet | (b) Stripes return | (c) Both, worst second |
|---|---|---|---|---|
| speed 1, no music | 2.24 | 0.16/s, 1 | 0.045/s, 1 | bound 2, model 1 |
| speed 4 (slider's end) | 8.96 | 0.64/s, 1 | 0.18/s, 1 | bound 2, model 2 |
| speed 10 (address), no music | 22.4 | 1.6/s, 2 | 0.45/s, 1 | bound 3, model 3 |
| speed 10, a pulse at 195 or 300 beats a minute | 22.4 | 2 | 1 | model 3 |
| speed 10, a random pulse, 30 pictures a second | 22.4 | 2 | 1 | **model 4** by this plan's own count |

A square patch a twentieth of the picture wide, its mean light:
- At 16:9 it spans 0.7 of a pair and the stripes alone give it 0.037 to 0.097, so their return
  cannot lift it by a tenth. At 4:1 it spans 1.6 pairs: 0.049 to 0.084, the same. At 1:1 it spans
  0.4 of a pair and can sit in one stripe: 0 to 0.138, so there the return does count.
- *Model*, 20 minutes at speed 10, 30 and 60 pictures a second, with no music, 195 and 300 beats a
  minute and a random pulse: at most 3 on each shape (1:1 under the indigo foot, met with no
  music). None over.

The 4: a dim moment in the music delays when a rise reaches a tenth, so a fourth can fall inside
the second. Counted as pairs of turns (up, then down by a tenth, then up), as `flash_tests.rs`
does, it is 3. So it is the strict count that fails, only at 30 a second, only past the slider's
end. But this plan's claim "3 at most, any music" is not so by its own count, and there is no room.

**Reshaping, the worst.** From 1:1 to 4:1 the pairs go 8 to 32: 24 changes, and one quarter turn,
in two seconds: 12 a second. A point near the middle goes from lit to dark at about half of them.
*Model*, speed 1, no music, points fixed on the surface:

| What the surface does | 30/s: most, share of points over 3 | 60/s |
|---|---|---|
| Nothing (16:9) | 1, 0 % | 1, 0 % |
| 1:1 to 2:1 in 2 s | 4, 5 % | 7, 18 % |
| **1:1 to 4:1 in 2 s** | **7, 51 %** | **7, 72 %** |
| **1:1 to 1:4 in 2 s** | **8, 62 %** | **10, 76 %** |
| Square, shape going between 1.0 and 1.01 ten times a second | 6, 58 % | 6, 58 % |
| Square, shape trembling by half a percent | 5, 54 % | 10, 61 % |
| 1.8125:1, trembling by half a percent | 7, 55 % | 17, 55 % |

The trembling rows change the shape on every picture, which is harsher than a hand. The drags are
not. Averaged over an eighth of the picture the stripes cancel (3 at most in the drags), so
`flash_tests.rs` as it counts today would pass this. A stripe on a wall is 5 to 20 cm wide: a
person sees it change, not the mean.

**Red.** The orange is a "saturated red" by WCAG's rule (its red is 0.90 of its light; the line
is 0.8). BT.1702-3 says a change to or from saturated red is harmful whatever its luminance, so
"under a tenth" does not cover it. The song takes the orange from 136 to 61 on WCAG's scale, where
20 counts. *Model*, speed 1: at 180 beats a minute and over, 4 red rises in a second (3 beats and
the foot arriving); at 300, 6. The orange feet cover about 6 % of the picture, under the quarter
the rule asks for, but near a big wall one foot fills what a person looks straight at. An orange
under the line and as light as the stripe: about `[0.61, 0.34, 0.08]` (0.138, red share 0.76). To
be looked at: this plan says lighter oranges look brown.

### 2. The stripes themselves

- 8 pairs on a square, 14 at 16:9, 32 at 4:1, over the whole floor, less the feet (about a tenth).
- Contrast: black to 0.139. In ratio that is full contrast, in light a seventh of white.
- They do not move or reverse. They fade out and in once a round.
- **Is there a setting over five pairs, over a quarter of the picture, at full contrast? All of
  them, all sizes, by default.** There is no setting with five or fewer.
- What it does to stay calm: dim (0.80 before, 0.139 now), an edge one pixel soft, a slow fade.
  It is calmer than the old look (10 pairs at 0.80), but still over the line of 0.1.
- On a real wall light is not 200 cd/m2 at white. A bright projector on a small wall gives more,
  so 0.1 here is the guidance's own reference, not a promise.
- **Would I show it in a room? Not as it is.** Yes once it has five pairs or fewer, or its stripes
  differ by under a tenth, and it stops redrawing itself when reshaped.

### 3. The fade

- 1.5 s out, 5 s gone, 1.5 s in, every 22 s at speed 1 (`:49-52`). It goes with the speed: 0.38 s
  at 4, 0.15 s at 10 (four or five pictures at 30 a second), once every 2.2 s.
- The music cannot make it faster. The speed dial cannot cut it: `Phase` carries on from where it
  is. *Model*: speed thrown between 0 and 10 every 0.1, 0.3 and 0.6 s gives 2 at most.
- Thrown between -10 and 10 it gives 9, but no live control goes under 0; only a file can hold a
  negative speed, and a file does not change in a show.
- **One cut is left:** `/source/<id>/restart` (`params.rs:419-425`) is taken for every generator,
  though the button is hidden for looks with no beginning. Sent while the stripes are gone, it
  puts them back in one picture. Sent again it stays at the start, so it is one flash, not a run.
  The same for every look; not this change's to cure.
- A cue fades opacity and does not touch the round.

### 4. Reshaping live

Yes, it depends on the shape on every picture: `sideways` (`:57`), `long` (`:58`), `pair` (`:59`),
and through `pair` where the stripes and the feet are. `SourceSet::sync_one` gives it the new shape
at each sync (`source_set.rs:284`), and corners move by hand and by address (`params.rs:285`). This
is the paper door's fault again. The plan names the turn under "Least sure of" and not the
stripes' recount. The turn sits at the commonest shape there is: at 256 by 256 the feet climb, at
257 by 255 (a surface 0.4 % wider than tall) they walk to the right.

**A repair that cures 1 and 2 together, for the writer to weigh:** always climb, and always the
same number of pairs, five, whatever the shape (as the old look did with ten). Then a reshape only
stretches the picture. A foot is then a share of the height, one pair long. `APART` stays at 7 or
more: closer couples pass three times a second at speed 10, four with the stripes' return. A
stretch that keeps 8 pairs of a fixed size does not do: on a tall surface being dragged the
stripes slide past a place as fast as the hand goes. To keep more pairs, the dark stripe must be
lit to about 0.045, and the indigo foot matched to it.

### 5. Determinism and bounds

- No clock, no random numbers, no state: drawn from `t`, the size and the tint.
- No size gives nothing to divide by: `Canvas::new` holds each side at 2 or more, so `long >= 1`,
  the pairs are 8 or more, `pair > 0` and `px <= 0.5`. At 1 by 1 it draws 2 by 2, a flat grey.
- Speed 0 holds the picture. A time that is not a number gives black and no panic (`clamp` and
  `as u8` both take it); negative time is handled by `rem_euclid`.

### 6. The tests

The first five and `nothing_in_it_is_near_white...` would fail on the old drawing (or not compile
without the new names); the two flash tests would too with music, by this plan's own count of the
old look. None is weakened and none was deleted. They do drive the real way in (`render_live`,
`GeneratorSource`).

Against the three lessons:
- **Length: not covered.** 150 pictures at 60 a second are 2.5 s, 25 s of the look at speed 10. The
  feet (6.25 s) and the round (22 s) only come back into step after 550 s of the look, 55 s at
  speed 10. At speed 3 the window is 7.5 s of the look. Nothing is counted at 30 a second, and that
  is where the 4 is.
- **Places that span stripes: not covered.** `most_rises` looks at single pixels.
- **Music and the dial: covered in part.** The pulse and a drag of the speed are tried together,
  over 3 s. A random pulse, which this plan says was counted, is not in the test file.

Missing, most important first:

1. **`a_surface_reshaped_while_it_shows_does_not_flash`**: a `GeneratorSource` at speed 1, no music;
   `set_shown_aspect` goes from 1.0 to 4.0 in even steps over two seconds and is then still for one,
   at 30 and at 60 pictures a second. Read `light` at 32 by 32 points fixed on the surface (the
   same share across and down of each picture). Assert that no more than a quarter of the points
   rise by a tenth more than 3 times in any second. Then the same from 1.0 to 0.25, and with the
   shape going by turns between 1.0 and 1.01, and between 1.80 and 1.8125, ten times a second.
   **It must fail on this commit** (model: 51 % to 76 % of the points in every one of these cases).
2. **`the_stripes_are_never_a_pattern_that_can_harm`**: at 1:2, 1:1, 16:9 and 4:1, along the line
   midway between the feet, at 4 s and at each half second of a round: five pairs or fewer, or lit
   and dark differ by under 0.1 of full light. Must fail on this commit (8 to 32 pairs, 0.139).
3. **`no_patch_rises_more_than_three_times_a_second_in_twenty_minutes`**: speed 10, at 30 and at 60,
   on 1:1, 16:9 and 4:1; points, and the mean of square patches a twentieth of the picture wide
   placed under each foot, between them and astride a stripe's edge; no music, 195 and 300 beats
   a minute as `exp(-since / 0.15)`, and a seeded random pulse. At most 3. Count turns as
   `worst_second` does, or the random pulse at 30 fails on points by the strict count (model: 4).
   Work out the few places wanted, not whole pictures, or mark the long run ignored.
4. **`the_music_never_makes_the_orange_a_red_flash`**: `ORANGE` whole and at 0.7 has less than 0.8 of
   its light in red. Must fail on this commit (0.90).

### 7. Compile, by reading

- Every name exists and can be seen from there: `cover` and `Canvas` (`canvas.rs`), and `mix`,
  `smooth`, `stripes`, `PERI` private in the parent, which a child module may use. The closures
  hold only `Copy` values. `WHITE` and `AMBER` are still used in `illusions.rs`. `size` is private
  in `generator`, and the test sits under it.
- `Range::contains` with a `&&usize` is the same form as `flash_tests.rs:67`.
- Least sure: what `run` in `the_feet_keep_their_shape...` makes of `dx * i` with `i: &i64`.
- Clippy pedantic: nothing seen. The casts used are allowed in `Cargo.toml`.
- 92, 247 and 398 lines. No U+2014 in any added line. `rustfmt --check` is clean on both files.

### Fixed

Nothing, and there is no patch: each finding needs a choice of design, not a small certain fix.

### Not decided by reading

- Whether the illusion still works with five pairs, or with grey dark stripes. Only a look will say.
- How the redraws of a drag look on the wall: the count of points says it flashes, the mean over an
  eighth of the picture says it does not. I take the points, because each stripe is hand-sized.
- How often a real drag sends a new shape; the model takes one a picture.

**SENT BACK.** The builder writes `a_surface_reshaped_while_it_shows_does_not_flash` first and sees
it fail, then `the_stripes_are_never_a_pattern_that_can_harm`, then repairs, then the other two.
