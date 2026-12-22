# gpu-time-in-heartbeat

Written 2026-12-22. Nothing here was built or run; only `rustfmt` and `scripts/todo.py check` ran.

The heartbeat and `frame.slow` gain `gpu_ms` and `gpu_by` (the heartbeat `gpu_slowest_ms` too).
`gpu_by` is `card` (timestamp queries), `wait` (wall clock from submit until found done) or `none`
(`gpu_ms` is then `null`).

**In the app today it is always `wait` or `none`**: the device the app draws with is made without
`TIMESTAMP_QUERY`, in the start-up path this change had to stay out of. See "Left on the to-do".

No pixel can change: no shader, pipeline, format, uniform or draw is touched. The composite pass
gets `timestamp_writes` only on a device made with the feature, which neither `GpuContext::headless`
(so `gpu_matches_software_oracle` and the goldens) nor the app asks for. Everywhere else the only
addition is a callback registered after the submit.

## Files changed

- `crates/lumap-render/src/gpu_time.rs` (new): the measure, `CardTime`, `GpuRenderer::card_times`.
- `crates/lumap-render/src/gpu.rs`: one field, its construction, one line where `prepare_at` calls
  `composite`, and four lines around its pass. `lib.rs`: the module.
- `crates/lumap-session/src/flight.rs`: `Stats::card`, `Stats::card_last`, `Second::card`.
- `crates/lumap-app/src/editor/gpu_caches.rs`: `serve_pictures` hands the times over each frame. It
  now takes the egui renderer's lock every frame, not only when a picture is waited for.
- `crates/lumap-app/src/editor/flight.rs`: the fields, `Flight::card_took`, `live_from`; `beat`
  takes the logger it writes to. `flight_card_tests.rs` (new): its tests.
- `crates/lumap-app/src/logging/mod.rs`: `json_of` is `pub(crate)`, for the test.
- `docs/developers/logs.md`, `docs/adr/0014-flight-recorder.md`, `CHANGELOG.md`.

## Tests written

`cargo nextest run -p lumap-render --all-features -E 'test(/gpu_time/)'`
- `a_card_without_a_clock_is_timed_from_outside_and_says_so`
- `a_card_that_never_answers_is_not_asked_more_and_more` (from the second reading)
- `a_card_s_own_clock_is_used_where_it_has_one_and_no_pixel_changes`
- `measures_nobody_asks_for_do_not_pile_up`

`cargo nextest run -p lumap-session --all-features -E 'test(/a_second_says_what_the_card_took/)'`
- `a_second_says_what_the_card_took_and_by_which_clock`

`cargo nextest run -p lumap-app --all-features -E 'test(/card_tests/)'` (a picture drawn by the
show's renderer, `serve_pictures`, then the heartbeat's values as the JSON file writes them)
- `a_heartbeat_without_the_card_s_clock_says_it_was_timed_from_outside`
- `a_heartbeat_has_the_card_s_own_time_where_the_card_has_a_clock`
- `a_picture_handed_over_before_the_show_went_live_is_not_counted`

Run again because their code was touched:
`cargo nextest run -p lumap-render --all-features --test golden`,
`cargo nextest run -p lumap-render --all-features -E 'test(/gpu_read/)'`,
`cargo nextest run -p lumap-app --all-features -E 'test(/a_heartbeat_is_written/)'`.

The two clock tests print "skipping: this adapter has no clock" and pass where the adapter lacks
the feature: look for that line before counting them as proof.

No test reads the new fields of `frame.slow`: that line goes to the process's one logger.

## To check by hand in the app

- Go live with a moving look, end the show, and read the `.jsonl`: heartbeats of the show have
  `"gpu_by":"wait"` and a `gpu_ms`; those of an editor at rest have `"gpu_by":"none"` and `null`.

## To check on the real rig

- `gpu_ms` during a show on the laptop: write a normal value into `docs/developers/logs.md`.
- The frame time with and without this change (the to-do asks for both numbers).

## Least sure of

- That `on_submitted_work_done` and `map_async` callbacks fire inside the same waiting
  `Device::poll` in wgpu 30. `Reading::finish_alone` relies on it for `map_async`.
- That lavapipe has `TIMESTAMP_QUERY` and gives a difference over zero for one pass.
- That a show really draws without a rest (taken from the comment in `flight_frame`). If it can
  rest, a `wait` time contains the rest and reads too long.
- That `eframe::Frame::_new_kittest` and its hidden `wgpu_render_state` field can be used from
  lumap-app (they are `pub` in eframe 0.37 and egui_kittest uses both).
- `log::info!(logger: logger, ...)` with a `&dyn Log`; read from the macro in log 0.4.34.
- That a second device from the same adapter is allowed on every backend CI tests.

## Left on the to-do

- Ask for the clock where the app's device is made (`run` in `crates/lumap-app/src/editor/mod.rs`,
  `WgpuSetupCreateNew`): wrap its `device_descriptor` so `required_features` is
  `adapter.features() & wgpu::Features::TIMESTAMP_QUERY`, as `Rig::new` in `flight_card_tests.rs`
  does. Then take "does not ask for that yet" out of `logs.md` and the ADR.
- A normal value in `logs.md`, and the cost measured with and without.

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was compiled or run except
`rustfmt --check` and `scripts/todo.py check`. **Verdict: ready for the lane.**

### A frame of a show

- `serve_pictures` has one caller, `LumapApp::ui`, after `frame` has returned. The other holders of
  egui's renderer lock are `prune_gpu_caches` (returned by then) and egui-wgpu 0.37's painter, which
  takes it while it paints. All are on the frame's own thread and none is open there, so the lock is
  neither held twice nor waited for. No worker has it.
- No `Device::poll` was added outside tests, and nothing on the frame path waits for the card.
- `Queue::on_submitted_work_done` in wgpu-core 30.0.1 also flushes pending writes. Straight after a
  submit there are none, so it takes the queue's locks and stores the callback, with no second submit.
- What a new projector picture costs: a boxed callback and a one-entry `Vec`. Small, not measured.
- Without an answer from the card the `wait` callbacks had no limit (one a picture). Now 16, as with
  the card's clock. Finished times were bounded already (64 in the renderer, 1024 a second).

### Pixels

No shader, pipeline, format, blend or draw order is touched. Without the feature `writes()` is
`None`, as before, and `resolve` records nothing.

### Settled from the source of the locked versions

- wgpu 30.0.1: every new call has the right arguments. `TIMESTAMP_QUERY` alone is enough for
  `RenderPassTimestampWrites`; the query indices, buffer usages and offset 0 pass validation.
  Callbacks of finished work run inside the same waiting `poll`, or inside `submit`, with no
  wgpu lock held. wgpu-core has no rule against a second device from one adapter.
- eframe 0.37: `Frame::_new_kittest` and `Frame::wgpu_render_state` are `pub`, and the features
  lumap-app asks for include them. No other test in the tree uses them; the renderer is made as in
  `ui_tests/pad_pictures.rs`.
- log 0.4.34: `logger:` with `target:` and key-values is an arm of `info!`, and `&T` is a `Log` for
  an unsized `T`, so `&dyn Log` is accepted.
- A show does draw without a rest: `ask_for_the_next_frame` asks for a frame whenever `show_mode` is on.

### Fixed

- `gpu_time.rs`, `CardTimer::begin`: the limit above, with a test.
- `gpu.rs`: `composite` has its old signature again; `prepare_at` sets `card.wanted` before it.
- `flight.rs`, `say_slow_frame`: needless brackets. `flight_card_tests.rs`: the closure's argument
  has its type, so that it does not hang on inference.
- `logs.md`: `wait` also holds time lumap itself was held up, so "up to a frame less" was wrong, and
  the picture in `frame.slow` is not always from an earlier frame.

### Does each test fail without the change

- `a_card_without_a_clock_...`: yes, no time would come back; measuring previews fails it too.
- `a_card_that_never_answers_...`: yes, without the limit the 17th is `Wait`.
- `a_card_s_own_clock_...`: yes where the adapter has a clock. Its last assertion, equal pixels,
  guards and would pass without the change.
- `measures_nobody_asks_for_...`: yes, without the limit in `keep`.
- `a_second_says_what_the_card_took_...`: yes.
- `a_heartbeat_without_the_card_s_clock_...`: yes; with the old early return in `serve_pictures` it
  finds `none`.
- `a_heartbeat_has_the_card_s_own_time_...`: yes where the adapter has a clock.
- `a_picture_handed_over_before_the_show_...`: yes, without the check on `live_from`.

`LUMAP_REQUIRE_GPU` is honoured as in the other GPU tests, but a missing clock passes even then. Run
the two clock tests with `--no-capture`; "skipping: this adapter has no clock" is not proof.

### Not decided by reading

- Whether lavapipe gives a difference over zero between the two stamps.
- The cost of a frame with and without.
- `frame.slow` has no test for its new values.

### For whoever lands it

- `cargo xtask docs`, and commit `site/`: `logs.md` is a page of the website and its page was not
  made again, so `check-site-docs` fails until then.
- `json_of` as `pub(crate)` is needed: the logger's other ways in go through the process's one
  logger, and a copy of the rule in the test would prove nothing. It adds no line (999).
