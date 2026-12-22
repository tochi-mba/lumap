# make-with-a-shader-file: the front end only

Written 2026-12-22 by reading. Not compiled, not run. **Nothing calls it, and it can put no light
anywhere**: drawing waits for the output limiter of made-things-stay-safe.

## Files changed

- `crates/lumap-render/src/made_shader.rs` (new): `HEADER` (the inputs and their bindings), `check`
  (a file and the inputs its thing lists, to a `MadeShader` or a `ShaderRefusal`).
- `crates/lumap-render/src/made_shader_tests.rs` (new)
- `crates/lumap-render/src/lib.rs`: the `pub mod` line only.
- `todo/make-with-a-shader-file.md`, `CHANGELOG.md`

No manifest changed. naga is reached as `wgpu::naga`: wgpu's default `wgsl` feature turns on naga's
`wgsl-in` through wgpu-core, and the validator is always there.

## Tests written

`cargo nextest run -p lumap-render --all-features -E 'test(/^made_shader::/)'` runs all of them;
none needs a graphics card:

- `a_good_shader_passes_and_says_what_it_reads`
- `the_header_hands_over_every_input_the_form_knows`
- `a_mistake_is_said_at_its_place_in_the_persons_own_file`
- `a_column_counts_letters_and_not_bytes` (second reading)
- `a_file_that_stops_too_soon_is_said_at_its_last_word`
- `a_comment_on_the_last_line_does_not_swallow_lumaps_part`
- `what_the_validator_finds_is_said_at_the_exact_line`
- `it_may_not_ask_the_graphics_card_for_anything_of_its_own`
- `it_may_not_start_itself`
- `it_may_not_read_what_its_thing_does_not_list`
- `it_needs_paint_written_the_one_way`
- `it_may_not_leave_a_setting_for_nobody_to_set`
- `it_may_not_take_a_name_lumap_uses`
- `a_built_in_name_it_reuses_does_not_reach_lumaps_part` (second reading)
- `a_file_too_long_is_refused_unread`
- `a_shader_that_flashes_passes_here` (says on purpose that reading does not judge light)

Then `cargo clippy -p lumap-render --all-features --all-targets -- -D warnings`.

## To check by hand in the app

Nothing: the app does not reach it.

## To check on the real rig

Nothing, and nothing may be tried there before the limiter is in and tested.

## Least sure of

- The exact words that come from naga 30.0.1 (`no definition in scope for identifier`,
  `redefinition of`, `unterminated block comment`): read in its `front/wgsl/error.rs`, not seen.
- That a validator error lists the outermost place first and the exact one last. The test for
  the exact line pins it.
- That the place of a file that stops too soon is at or after its last word.
- That `HEADER` passes naga's uniform layout rules (the `@align(16)` lists, the 16-byte hand). The
  good shader's test fails if not.
- naga's own words are kept after "lumap cannot read this:" and "This cannot be drawn:". The
  validator's can hold a bare number such as `[3]`, which is not plain; the to-do asks for a
  plain first sentence, and this is only half of it.
- An input that is read and thrown away is dropped by naga's own tidying before `check` looks, so
  it is neither refused nor in `uses`. What runs never reads it.
- The line of an entry point is found in the text, since naga keeps none. One written inside a
  block comment above the real one would be named instead.
- Choices of mine: a uniform for each input instead of one struct, so what a shader reads can be told
  whole and the names are the form's own; the person writes `paint` and lumap owns the entry points;
  64 KB; 16 surfaces of four corners each.

## Left on the to-do

Everything that draws or is seen, listed in order in the to-do: drawing through the limiter and
the frame-time guard, binding and filling the inputs, `bar_phase` in the form (the exact line is in
the to-do), watching the file, the app's way in, sliders, trails, ShaderToy, `lumap render --look`,
`docs/developers/shaders.md`, and a stack deep enough for a stranger's file.

## Second reading

Read 2026-12-22 against naga 30.0.1, wgpu 30.0.1 and wgpu-core 30.0.1 in the cargo registry.
Nothing compiled, nothing run.

**Checked, and right by reading**

- `wgpu::naga` is public on every native target (`wgpu/src/lib.rs`, `cfg(wgpu_core)`), and wgpu asks
  wgpu-core for `wgsl` there itself, which turns on naga's `wgsl-in`. No manifest change is needed.
- Every naga call, type and field used: `parse_str`, `ParseError::labels` and `message`,
  `Validator::new` and `validate`, `WithSpan::spans` and `as_inner`, `Span::to_range`, the arenas'
  `iter` and `get_span`, `Module`, `Function`, `TypeInner` (it has `PartialEq`), `Scalar::F32`.
- Places: naga's spans are bytes from the start of the whole text. The code takes `HEADER.len()` off
  and counts lines and letters itself, so naga's byte columns (`location`) are never shown. `HEADER`
  ends with a line end. CRLF, a BOM, a tab, letters of more than one byte and a file that stops
  early all come out right. A file with old lone-CR line ends counts as one line, as in naga.
- A validator error lists the function first and the exact expression last (`WithSpan::and_then`).
- `HEADER` against `valid/type.rs` and `valid/interface.rs`: lists start at 16, strides are 64, 16
  and 32, one uniform per input, bindings 0 to 10 in group 0 with none twice. An unused global is
  no fault. None of its names is on naga's reserved list.
- The refusals read the parsed module, not the text; only the line of an entry point is found in
  the text. Spaces, comments, `@compute`, a second `@fragment`, a wrong `paint` and a header name
  taken by `const` or `alias` cannot get round them. Recursion is refused by naga's own ordering.
- "What it reads" is every use of an input in every function, called or not, so a helper that
  reads one is counted. It can only count too much, never too little.
- No code outside this module and its tests names it.

**Fixed**

- `made_shader.rs`, `WAY_IN`: it used `i32`, which a file may give a new meaning (WGSL allows it).
  `alias i32 = u32;` passed the check and moved lumap's own corners; a function called `i32` was
  refused at line 1 for no fault of its own. It now uses only types `HEADER` uses too. New test.
- `made_shader.rs`, the module's words and `check`'s: they now say plainly never to give it a
  stranger's file on the app's own thread, and that a chain of names goes as deep as a long sum.
- The to-do, step 9: it now blocks opening anybody else's file. wgpu reads the text again when it
  makes the shader, so a big stack for `check` alone does not mend it.
- Three tests quoted naga's words. The words were right, character for character, but would break
  when naga rewords them. They now pin lumap's own words, the place, and the name naga must say.
- New test for the column after a letter of two bytes.

**A correction to "Least sure of"**: an input that is read and thrown away is not dropped. Both
`let x = music.beat;` and `_ = music.beat;` are kept as named expressions (`compact/functions.rs`),
so it is counted, and refused when it is not listed.

**Does each test fail without the change?** Every one calls the new module, so none compiles
without it. Taking one part out: the BOM line fails the Windows half of the mistake test; taking
`HEADER.len()` off fails every line test; counting bytes fails the column test; `i32` back in
`WAY_IN` fails the built-in name test; each refusal taken out fails the test that names it.
`a_shader_that_flashes_passes_here` holds a limit on purpose, not a feature.

**Could not decide by reading**: whether clippy finds something, and how deep a stack a hostile
file really needs.

**For the lead**

- `discard` passes. Such a pixel keeps what was under it, so the limiter has to look at the picture
  that goes out, not at what the shader returned.
- A file that gives `f32`, `u32` or `vec2` a new meaning is refused, but at line 1 with naga's
  words, because the fault shows up in the header.
- naga's own words still follow lumap's; the to-do asks for a plain first sentence.

Verdict: ready for the lane.
