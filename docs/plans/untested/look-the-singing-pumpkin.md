# The singing pumpkin

A new Library look, written 2026-12-22. Not built and not run: no Rust here has been compiled.
The second reader changed how the face moves: where this page and "Second reading" below differ,
the second reading is what the code does. What was run is a Python transcription of the same formulas, kept outside the repository: its
pictures were looked at, and the numbers marked (Python) below come from it.

## Files changed

- `crates/lumap-sources/src/generator/library/singing_pumpkin.rs`: the drawing (new).
- `crates/lumap-sources/src/generator/library/singing_pumpkin_tests.rs`: its tests (new).
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm in `render`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::SingingPumpkin`.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Seasonal, label, and
  `cycle` (one pumpkin's turn: 2 seconds at speed 1, four beats of a song).
- `crates/lumap-core/src/project/tests.rs`: the count (64) and the list of seasonal kinds.
- `crates/lumap-core/src/looks.rs`: the `Look`, at the end of the seasonal ones.
- `crates/lumap-core/src/looks_tests.rs`: the count (60) and the list of looks that move with
  the music.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test at the end.

No schema bump: `SCHEMA_VERSION` guards the shape of old files, and no old file holds the word
`singing_pumpkin`. An older lumap cannot open a show that uses it, as with every new look.

## The four things about people

1. **Light rising three times a second.** The candle's two waves are 1.1 and 1.6 radians a second,
   7 % in all, so at speed 10 (the fastest `safe_speed` allows) it brightens at most 3 times a
   second. A beat opens the mouth and lifts the brows at once and they fall back smoothly; the
   beats the looks are told of are at most three a second (`BEAT_GAP_LEAST` in
   `crates/lumap-session/src/pulse.rs`). The mouth does not read `AudioPulse::env`, which is raw.
   Over 8 by 8 places no place rose by 0.05 or more over three times in a second, at speeds 1 and
   10, in silence and at 180 beats a minute, square, wide and tall (Python). **Not ruled out:**
   counted pixel by pixel, up to 2.2 % of the pixels rose by a tenth four times in a stretch of a
   second at 180 beats a minute (the fourth beat falling on the stretch's edge), and on a shelf of
   three at speed 10 up to 1.1 % rose four or five times, where a new turn and the beats meet on
   the edge of a mouth or an eye (Python, with the candle's waves a little faster than now).
   No limiter was added, as the brief says.
2. **Never white.** The colours are drawn in, so even a white tint gives at most 217, 165, 69 of
   255 (Python). `it_is_orange_and_never_white_however_it_is_cut` holds it.
3. **Eased.** Turns, faces and eyes ease in and out and the half-minute loop meets itself in a
   grin. The mouth on a beat opens in one frame, as every look's beat answer does. The look itself
   does not fade in from black: no look does, a cue's crossfade does that, and a look that is black
   at 0 seconds would fail `all_45_looks_render_end_to_end_through_source_set_and_scene`.
4. **Tests that loop over every look**, read one by one:
   - `looks_tests.rs`: unique name, a look for the kind, label is the look's name, plain id. Met.
   - `dial_tests.rs`: no dial, no beginning, no hour, so its lists stay as they are.
   - `flashing.rs`: no flash rate; the cycle's four beats are over the fewest (0). Met.
   - `flash_tests.rs`: met with room (point 1); that test plays it without music.
   - `wall_tests.rs`: `native_size` is the square default; at 12 and 20 s the picture changes no
     more than just before (Python).
   - `generator/mod.rs`: deterministic, 1.25 s and 2.3 s differ at 32 pixels (Python, a third of
     the bytes), red stays 0 under a green tint, alpha is the tint's. Its cost against the others is
     **not known**.
   - `helpers_tests.rs`: no tuning is used, so both loops hold.
   - `parity_all_content.rs`: over 20 lit pixels at 64 by 36, at 0 s.
   - **One fails, for every look in `library/`:** see "Least sure of".

## Tests written

`cargo nextest run -p lumap-sources generator::library::singing_pumpkin` runs:

- `the_mouth_is_shut_in_silence_and_wide_at_full_level`
- `it_pulls_a_face_every_half_minute_with_or_without_music`
- `three_on_a_shelf_take_turns_of_four_beats_and_are_stacked_on_a_door`
- `it_stands_whole_in_true_black_at_any_shape_and_draws_the_same_twice`
- `it_is_orange_and_never_white_however_it_is_cut`
- `the_candle_burns_slowly_however_fast_it_runs`
- `the_music_changes_no_pixel_by_as_much_as_a_flash_does`
- `no_pixel_brightens_more_than_three_times_a_second_whatever_the_music_does`

`cargo nextest run -p lumap-app the_singing_pumpkin_goes_on` runs
`the_singing_pumpkin_goes_on_the_chosen_surface_with_the_music_on_and_one_undo_takes_it_away`.

Changed: `cargo nextest run -p lumap-core looks project::tests dial_tests`. The loops over every look:
`cargo nextest run -p lumap-sources generator` and
`cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Library, Looks: the tile "The singing pumpkin" reads as a pumpkin at tile size.
- On a square, a wide shelf (over 2.4 times as wide as tall) and a door (over 1.7 times as tall as
  wide): one, three side by side, three stacked.
- With a song: the mouth fills with light from the grin down, one long note every four beats, and
  the turns change with it. Is it plain enough that it sings? It is lit softly on purpose.
- Fourteen seconds in: a wink; half a minute later it looks left and right; half a minute after
  that, an "oh".
- The look's settings: "Friendly to spooky", 0 to 1, starts at 0.3.
- `cargo test -p lumap-sources -- --ignored --nocapture generator_costs`, in release, and
  600 frames at 960x540.

## To check on the real rig

- On the round lamp: does someone not told call it a pumpkin?
- Is the skin bright enough, and do the ribs show, on the lamp's own colour?
- With drums, sung verses and a very quiet song: does it look as if it sings, and is any of it
  tiring to sit beside?

## Least sure of

- **`the_look_generators_render_and_the_first_batch_kinds_do_not`** in
  `crates/lumap-sources/src/generator/looks.rs` fails for every look in `library/`: its
  `elsewhere` does not ask the new folder. It needs one line after the `seasonal` one, once for
  all the new looks (not edited here, as every writer would):
  `.or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))`
- When lumap's own player falls under the silence level, the pulse drops to nothing in one frame
  (`PulseFollower::hear`), so the mouth shuts at once; a song that cuts in and out quickly would
  open and shut it as quickly. A look is a pure function of the pulse and cannot smooth this; the
  pulse would have to. Not measured.
- Nothing is baked, though the to-do says skin and ribs are: each pixel of a pumpkin works out
  its rib and, near the face, every hole. The cost is not measured.
- Small helpers of its own, `mix` and `lay`; no shared one was found in `canvas.rs`.
- Seasonal rather than Party: a person looks for a pumpkin by the time of year.

Claims in the to-do that were found false or could not hold:

- `env` is not smoothed (`Ear::peak` is the last level heard), so a mouth tied to it would flicker.
- The pulse carries no beat count. Four beats come from `GeneratorKind::cycle` and "Keep the
  beat", with a song the show maker listened to; otherwise a turn is 2 seconds.
- The tile cannot show the mouth open: a preview is drawn in silence, when the mouth is to be shut.
  It shows the grin.
- `brightest` and `black_share` are private to `wall_tests.rs`; the tests here have their own.
- `flicker` in `nature.rs` is private and has a wave of 7.7 radians a second, too fast at speed 10;
  this look has its own.
- The skin tint is the ordinary tint, white by default, with the orange drawn in.

## Line for the looks page

**The singing pumpkin**: A friendly carved pumpkin that sings along with the music, one on a round lamp, three taking turns on a shelf, or three stacked on a door.

## Left on the to-do

- The hint "Friendly for small children" on the dial, and a UI test that finds the dial by its label.
- Eyebrows on the beat, eyes shut in long loud passages, pupils that watch the singer: taken out by
  the second reader, as each moved a bright shape with a pulse that can jump. They can come back
  when the pulse a look is given is smoothed, silence included.
- Flicker speed as a setting of its own: a look has one speed.
- Following the voice's bands: the pulse carries none.
- `crates/lumap-core/src/looks/occasions.rs`: "The singing pumpkin" first under "halloween" and in
  "kids", so a search finds it.
- The counts and words in README, docs and site, its entry in `docs/terms.json`, the
  changelog, the frame time, and renders through `lumap render`.

## Second reading

Read 2026-12-22 by someone who did not write it. Nothing was built or run; numbers marked (Python)
come from a transcription of the formulas as they now stand, kept outside the repository.

**What the reading found.** The writer's doubt was right. The mouth, eyebrows and eyes were bright
shapes moved by `beat_hit` and `bass`. Beats come at most three a second (`BEAT_GAP_LEAST`), but
a live-heard song up to 180 beats a minute is passed on as it is, the tempo finder reports up to 195
(`MAX_BPM`, live_ear.rs), and the whole pulse falls to nothing in one frame when the sound goes under
the silence level. A look remembers nothing, so no easing inside it can answer the last.

**What was changed** (all in `library/singing_pumpkin.rs` unless said; more than thirty lines of new
logic, so a third reader should read these):

- `Face` is now `note`, `wink`, `oh`, `look`. Only `note` reads the pulse, and of it only `bass`.
- `face`: one eased note a turn (four beats), for a lone pumpkin too; the rest hum (`HUM`). Every half
  minute, with or without music: a wink, a look left and right, an "oh", by the time alone.
- `lip`, `mouth`, `throat`: the bright cut is the grin or the "oh"; the mouth of a song opens under it.
- `lit_by_song`, `to_light`, `from_light`, and the constants `THROAT`, `ROOM`, `LUMA`: the open mouth
  is the skin made brighter, mixed as light, by at most 0.08 of full light. `skin` calls it before the
  bright holes are laid on top.
- `cut`: the brows follow `oh`, the right eye `wink`. `candle`: waves of 0.5 and 0.8 radians a
  second (0.6 for the lean), six parts in a hundred.
- `draw` takes the dial; `library/mod.rs` hands it over in `render_dialled`; `GeneratorKind::dial`
  has "Friendly to spooky", 0 to 1, default 0.3; the list in `project/dial_tests.rs` has the kind.
- The tests above. The two about light now look at every pixel.

**The four checks.**

1. **FLASH.** `flash_tests.rs` counts a rise of a tenth of full light or more from the last dip.
   *Music:* it changes a pixel only through `lit_by_song`, which adds between 0 and 0.08; a tint only
   makes that smaller; the byte rounding makes it 0.082 at most (Python, three tints, both ends of
   the dial). So any two pulses, one frame apart or not, differ by less than a rise, and the music
   alone can never make one, at any tempo or with a song that cuts in and out.
   *Time:* the bright shapes move only in a face pulled, once in 30 seconds of the look's clock, so once
   in 3 seconds at speed 10; the candle rises at most twice a second at speed 10.
   *Both:* a pixel the music trembles can only rise again after the time has moved it, so the count is
   the time's. Counted pixel by pixel at 48 by 48, 100 by 40 and 40 by 100, speeds 1, 5, 6, 10 and
   -10, in silence, at 195 beats a minute, and cutting in and out every frame and every other frame:
   never over 2 a second (Python). Three is the limit.
2. **WHITE.** 216, 164, 69 of 255 at most with a white tint (Python); the assert is in
   `it_is_orange_and_never_white_however_it_is_cut`, at both ends of the dial.
3. **EASING.** Notes, turns and faces ease in and out and the half minute meets itself in a grin. The
   open mouth goes at once when the sound does, by under a tenth of full light. When a song starts
   or is scrubbed, `SongLock` may put the look's clock on by whole turns: which mouth is open then
   changes at once, again by under a tenth. If that lands in or out of a pulled face, an eye or the
   mouth changes at once, a single time.
4. **LOOPS.** Each test's body read against the look: the counts (64 kinds, 60 looks), the music and
   seasonal lists, the dial list, `told_nothing_every_look_draws_what_it_always_drew` and
   `a_dial_at_its_default_draws_the_look_it_always_was` (`draw` with no dial and with the default give
   the same number), `every_generator_is_deterministic_and_consistent` (1.25 s and 2.3 s still
   differ with the slower candle: 6 % of the bytes at 32 pixels, white tint, Python),
   `no_look_jumps_where_its_loop_comes_round`, `flash_tests.rs`. The line looks.rs needed is in
   `crew5/base`.

**What a build is most likely to reject:** the array of `&dyn Fn` in the last test; a pedantic lint in
`lit_by_song`.

**Risks left.** At speed 10 with no song kept, a lone mouth swells five times a second, by under
a tenth of full light: no flash by the count, but restless. Turning the dial fast moves bright edges as fast
as the hand, as with any look's dial. The open mouth is much softer than the grin: whether it
reads as singing on the lamp is the owner's to see. The frame time is not measured, and a pixel of the
open mouth now costs nine powers.

Verdict: ready for the proving lane, after a third reader has read the new drawing.
