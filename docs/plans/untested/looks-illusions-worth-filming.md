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
