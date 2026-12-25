# 0005: Looks Get One Dial, the Hour of the Show, and Start Again

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `looks-know-hour-beat-and-dial`

## Context

A look (`SourceKind::Generator` with a `GeneratorKind`) is drawn on the processor by
`crates/lumap-sources/src/generator/`, as a pure function of the look's own clock, its tint
and (when *Move with the music* is on) the music's pulse. More than thirty planned looks
(candles that burn down, lanterns, creatures, set-up tools) need more than that:

1. one number of their own (how long a candle burns, how many stars), set by a person;
2. the time of day, the date, and sunrise and sunset, so a look can follow the real day;
3. which beat of the song it is, so a look can alternate sides;
4. a way back to their beginning, since a look has no playback and starts wherever the show's
   clock happens to be.

They also need two cheap ways to draw: something that grows (a web, writing) costs a full
redraw a frame today, and drawn depth has no shared shading.

Constraints: a look must cost about 0.5 ms a frame and never more than 3 ms, because a room
may show twenty at once; nothing may change a look's speed while it runs (a changed speed is a
jump); a look must be right with no music and no scan; old show files must load and unchanged
files must not change; goldens and previews must not move.

## Decision

1. **One dial, not many.** `SourceKind::Generator` gains `dial: Option<f32>` (0 to 1,
   `#[serde(default, skip_serializing_if = "Option::is_none")]`, so no `SCHEMA_VERSION` bump)
   at the address `/source/<id>/dial` (`get_param` / `apply_patch` in `project/params.rs`).
   `GeneratorKind::dial()` (`project/generators.rs`) returns a `Dial`: the label a person sees
   ("How many stars", never the word "dial"), the range it stands for, its default, and
   whether it counts whole things. A look without a dial returns `None`, has no address and
   shows nothing. `None` in the file is the default, and the default must draw exactly the
   picture the look drew before it had a dial. First user: *Starfield* (`Stars`), whose
   default 0.5 is its 120 stars of old. The optional short text a pair of planned looks need is left
   for those looks to add the same way; no existing look needs one.
2. **The hour reaches a look the way the music does.** `lumap_sources::ShowHour` (`hour.rs`:
   seconds since local midnight, the local date, today's `SunTimes`) is handed out by
   `FrameSource::set_hour`, next to `set_audio_pulse` and `set_song_place`: `SourceSet` keeps
   it, passes it to every source, to a source put in later, and across the content thread in
   `TickRequest`. The editor sets it once a frame in `poll_sources` from
   `Editor::show_hour` (`state/room_time.rs`), which reuses the room clock already read there
   (`clock_reading`), the show's place (the Ambient location, guessed from the time zone until
   set) and an hour held on the wall for a photograph. Nothing reads the environment per frame.
   A look opts in with `GeneratorKind::knows_the_hour()`; the generator source passes the hour
   only to those. First user: *Sun shafts*, whose sun stands where the real one does and
   reddens when low. Through the night it slides back under the horizon from right to left,
   so it never jumps at sunset or sunrise.
3. **A held clock holds its date.** `LUMAP_CLOCK_TIME` already held the date at the March
   equinox (`timepiece::FIXED_DATE_UNIX`, used by `FixedClock` and by the editor's
   `clock_reading`), so nothing had to be added: a test with a held clock gets 2026-03-20 and
   sunrise and sunset near six and six.
4. **The beat count was already there.** `FrameSource::set_song_place(SongPlace { beats, bpm })`
   gives every source the beats since the song began, whenever a song (or music heard outside
   lumap) has known beats. No running count was added to `AudioPulse`: with no known song, a
   beat is only a guess from loudness, a count of guesses drifts and double-counts, and a look
   that alternates sides on it would flicker. A look alternates on `SongPlace::beats` and falls
   back to its own clock.
5. **Start again is the momentary address films already use.** `/source/<id>/restart` bumps a
   never-saved `restart_token` (`#[serde(skip)]`) on the generator, exactly as
   `Playback::restart_token` does for a film. The generator source puts its phase at 0 on the
   next frame and carries on at its speed; a source opened again with the same token does not
   start again by itself. The inspector shows *Start again* only for
   `GeneratorKind::has_beginning()` looks (first: *Tetris*, `Blocks`). A look held on the
   song's beats (*Keep the song's beat*) keeps following the song.
6. **Two helpers** in `generator/helpers.rs`: `Timed` / `TimedLayer`, a layer worked out once
   per size (when each pixel lights and how bright) that each frame only compares with the
   clock, after the pattern of `EmbeddedTex::still`; and `relief`, which shades a shallow height
   map with a soft light from the upper left (1 where flat, never under a third). The ignored
   `generator_costs` test prints their cost, and that of *Starfield* at its fullest and *Sun
   shafts* told an hour.

## Alternatives Considered

- **Many named parameters per look** (a `HashMap` of settings, or a field per look): every look
  would grow its own addresses, inspector code and docs, and cues and MIDI would need to learn
  each. One dial with a per-kind meaning gives every look one control under its own name with
  no new code outside `GeneratorKind::dial`. A look that needs a second number should be split in two.
- **Reading the clock inside each look** (as `ClockSource` does with `WallClock`): every look
  would read the system clock and the environment once a frame, a held hour for a photograph
  would not reach them, and neighbouring looks could disagree by a frame. Handing one `ShowHour` out
  keeps the hour an input like the pulse: the same hour draws the same picture.
- **A running beat count in `AudioPulse`**: see decision 4.
- **A session command for Start again** (like `/paint/<id>/clear`, a process-wide counter): it
  would bypass `configure` and the content thread's sync, and would not reach a source opened
  later. The project token already reaches every source through `configure`.

## Consequences

- Struct literals of `SourceKind::Generator` now name `dial` and `restart_token`.
- Renders, previews and goldens have no hour and leave dials unset, so their pictures do not
  change; `render_tuned` with no tuning is `render_live`, and a test holds every kind to it.
- A new look that wants a dial adds one arm to `GeneratorKind::dial`, a label to
  `docs/ordinary-names.txt` or `docs/terms.json`, and must draw its old picture at the
  default. A look that wants the hour adds itself to `knows_the_hour` and reads
  `Tuning::hour` in `render_tuned`; it must draw something right at every hour, and move
  smoothly from one minute to the next.
- The cost rule stands for every new look: about 0.5 ms a frame, never over 3 ms, checked with
  `cargo test -p lumap-sources -- --ignored --nocapture generator_costs`.
