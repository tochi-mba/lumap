# The heartbeat says how long the graphics card took

Written 2026-12-22, not built or run. A dangerous kind: it adds work to the projector's draw
path, so it needs a second reader before it lands.

**What it does.** The composite pass of a projector's own window (`GpuRenderer::prepare`, not
the previews) also writes the card's clock where it begins and ends. A second small submission
copies the two numbers into a buffer, which is read two frames later or never. The heartbeat and
`frame.slow` gain `gpu_ms` and `gpu_ms_known`; `run.gpu` gains `gpu_ms_known`. With no time,
`gpu_ms` is `null`, never zero.

## Files changed

- `crates/lumap-render/src/gpu_timing.rs` (new): `PassTimer`, the bounded `Waiting`, `GpuRenderer::pass_times`.
- `crates/lumap-render/src/gpu.rs`: the `timer` field, a `timed` flag from `prepare` down to `composite`.
- `crates/lumap-render/src/gpu_context.rs`: `optional_features`, asked for by the headless device too.
- `crates/lumap-render/src/lib.rs`: `mod gpu_timing;`.
- `crates/lumap-app/src/editor/event_loop.rs`: `with_the_card_s_clock` adds the feature to what
  eframe asks a device for. The plainer home is `run` in `editor/mod.rs`, which another crew holds.
- `crates/lumap-app/src/editor/gpu_caches.rs`: collects the times once a frame.
- `crates/lumap-app/src/editor/flight.rs`, `flight/card.rs` (new): the numbers and the two log lines.
- `crates/lumap-app/src/logging/why_tests.rs`, `cap_tests.rs`: tests only; `written` gives a test the real logger over a real file.
- `docs/developers/logs.md`, `docs/adr/0014-flight-recorder.md`: the values, and what they leave out.

No new dependency, no new cargo feature, no schema change, no shader and no golden touched.

**The lane must run** `cargo xtask docs` and commit what it writes: `docs/developers/logs.md` is
on the site, and `check-site-docs` fails until its page is made again.

## Tests written

- `cargo nextest run -p lumap-render gpu_timing --no-capture`
  - `what_waits_is_bounded_and_the_oldest_makes_room`
  - `a_pass_is_looked_at_two_turns_later_and_one_late_answer_holds_up_no_other`
  - `two_readings_of_the_card_s_clock_make_a_time_or_none`
  - `a_projector_s_pass_is_timed_or_unknown_and_no_pixel_moves`: six pictures with and without
    timing, byte for byte the same; prints whether the adapter has the clock.
- `cargo nextest run -p lumap-app flight --no-capture`
  - `a_second_has_its_median_pass_and_a_slow_frame_the_newest`
  - `a_heartbeat_with_no_time_from_the_card_says_so_and_never_zero`: the JSON line read back from the file
  - `the_time_the_card_took_over_a_projector_reaches_the_heartbeat_in_the_file`: three frames, then the JSON line
  - `a_heartbeat_is_written_while_frames_are_drawn_and_thinned_at_rest` (changed: `beat` takes the log and the card's times)
- `cargo nextest run -p lumap-app the_window_s_device_is_asked_only_for_what_its_adapter_has`
- To run again unchanged: `cargo nextest run -p lumap-render` (above all `gpu_matches_software_oracle`
  and the goldens) and `cargo nextest run -p lumap-app logging`.

Why no pixel should change: the shaders, pipelines, uniforms, draw order, load and store are the
same. The one difference in the pass is `timestamp_writes`, which writes to a query set, not to a
texture. The copy is another encoder that touches only two buffers of its own. The oracle test and
the goldens now run on a device with the feature on (where the adapter has it), and
`render_to_image`, which they mostly use, is not timed at all.

## To check by hand in the app

- Start lumap, open a projector window on a moving look, wait ten seconds, close. In the run's
  `.jsonl`: `run.gpu` has `gpu_ms_known`; heartbeats have a `gpu_ms` above zero where that is true.
- Freeze the picture: heartbeats go to `gpu_ms: null`, `gpu_ms_known: false`.
- The text log has no "graphics error" line and no "graphics card's time" warning.

## To check on the real rig

- DirectX 12 with the projector lit, ten minutes: no black, no stutter, no new missed pictures.
- `frame_ms`, `slowest_ms` and `missed` with this change and without it, same show, five minutes
  each. The to-do asks for both numbers in the pull request. They are not measured.
- With two projectors: a time still comes back every second.
- What `gpu_ms` normally is on the laptop, to put in `docs/developers/logs.md`.

## Least sure of

API read from the sources of wgpu 30.0.1 (`Cargo.lock`), not from memory:

- `wgpu-types/src/features.rs:1663` `TIMESTAMP_QUERY`; `wgpu-core/src/instance.rs:901` a device
  request fails for a feature the adapter lacks, hence `adapter.features() & TIMESTAMP_QUERY`.
- `wgpu/src/api/render_pass.rs:603` `RenderPassTimestampWrites`; `command_encoder.rs:233`
  `resolve_query_set` (offset a multiple of 256, here 0); `:117` `copy_buffer_to_buffer`.
- `wgpu/src/api/queue.rs:302` `get_timestamp_period`, nanoseconds a tick; `device.rs:496`
  `create_query_set`, `:542` `push_error_scope`; `buffer.rs:620` `get_mapped_range` gives a `Result`.
- `wgpu-core/src/device/queue.rs:1541` and `:1565`: each `submit` polls without waiting and then
  runs the map callbacks, so nothing here calls `device.poll`.
- `egui-wgpu 0.37.0/src/setup.rs:206` `device_descriptor`, called at `lib.rs:248`.

Every line that can fail at run time, and what then (a release build aborts on a panic):

- `create_query_set` / `create_buffer` in `PassTimer::new`: caught by error scopes; a warning, and no timing.
- `get_timestamp_period` in `PassTimer::new`: on DirectX 12 wgpu-hal calls `.expect` (`dx12/mod.rs:1849`),
  which would end lumap at start, never mid-show. wgpu-core already calls it when it makes any device.
- `timestamp_writes` on the pass: the one thing the picture depends on. An invalid query set would
  make the composite invalid and the wall keep its old or a black picture. It is checked once in
  `new` and never destroyed; the indices are always below its count and differ.
- `create_buffer` in `ask` (graphics memory full), `resolve_query_set`, the copy, the second
  `submit`: an error goes to the renderer's logger, not a panic; the composite is already
  submitted. The map is then refused, and timing stops for the run with one warning.
- The resolve is in another encoder than the writes, so wgpu-core defers it to the submit
  (`command/memory_init.rs:339`), where it unwraps a query set and buffer that must not be
  destroyed. Nothing destroys them.
- `get_mapped_range` in `turn`: an error stops timing. No indexing: `get` is used on the bytes.
- A lost device: every call fails as the renderer's own do, and the existing restart takes over.
- An answer that never comes: held, up to 32, then pushed out by newer ones.

Also unsure of:

- The cost of one more `submit` for each projector in each frame. Not measured.
- On lavapipe the begin and end times might be equal; then the `can` branches of two tests fail.
  Look at the driver before the test.
- Lavapipe probably has the feature (wgpu asks for 36 valid bits), so the "cannot" side of the
  two device tests may never run here. The `null` line is proved by its own test either way.
- `log::info!(logger: out, ..)` with `out: &dyn Log`, read from `log` 0.4.34's macros.
- One test calls `log::set_max_level`; under plain `cargo test` that lasts for the process.

False or loose in the to-do, checked against the code:

- "files: gpu.rs" is not enough: eframe makes the app's device, so the feature is asked for in the app.
- "The projector pass" is two. Mixing the surfaces is lumap's own pass and is timed. The post
  pass (colour, edge blend) is drawn inside egui's pass, which `TIMESTAMP_QUERY` cannot split.
  So `gpu_ms` is less than all the card did.
- `frame.slow` cannot say whether the card was late in that very frame: the time comes two frames
  later. It carries the newest one known, at most a second old.
- The to-do's `gpu_ms_known: false` cannot tell "this card cannot" from "no new picture";
  `run.gpu` says the first.

## Left on the to-do

- The frame time with and without it, and a normal value on the laptop for the docs.
- The post pass, the previews and egui's own drawing are not timed.
- `lumap logs why` does not read `gpu_ms` yet, so the verdict never blames the card.
