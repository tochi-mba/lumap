# 0004: Show A/V Sync Clock, Pre-Roll Barrier, and Two-Way Mutual Buffer Lock

- **Status:** Accepted
- **Date:** 2026-12-18
- **Related todo / PR:** `show-av-sync-and-mutual-buffer-lock`

## Context

Shows combine soundtrack playback (`Jukebox` / `MixedAudioOut` / `Ffplay`), timed cue lists
(`CueRunner`), and live video decoders (`VideoSource`). Previously:

1. `Jukebox` only pulled cues along once drift exceeded `80 ms` (`DRIFT = 0.08`) and ignored stalled
   audio voices so video/cues could keep advancing past a buffering soundtrack.
2. Video stalls never paused audio or cues, causing films and music to separate during disk or
   decoder hiccups.
3. On `GO` or cue jumps, audio and surface films raced each other into frame 0 instead of starting
   together after a bounded pre-roll wait.
4. `SCHEMA_VERSION` must stay `2` so existing `.lumap.toml` show files round-trip cleanly without
   migrations.

## Decision

1. **Pure clock coordinator (`crates/lumap-session/src/state/av_sync.rs`):**
   `AvSyncCoordinator` is a pure, deterministic state machine with zero I/O or wall-clock sleeps.
   - `ShowAvSyncMode` has two variants: `StrictLock` (default, *"Keep audio and video locked (wait on buffer)"*)
     and `NeverPauseAudio` (*"Never pause audio (live DJ)"*).
   - The mode persists in `Project::extra["show_av_sync_mode"]` (omitted when default `StrictLock`),
     keeping `SCHEMA_VERSION = 2`.
2. **Authoritative audio-driven master clock:**
   When soundtrack audio is playing and healthy, `Jukebox::authoritative_position()` drives
   `AvSyncCoordinator::master_clock()` directly and `Jukebox::set_strict_sync(true)` tightens drift
   correction from `80 ms` to `20 ms` (`STRICT_DRIFT = 0.02`), eliminating accumulated frame-time
   error over long shows.
3. **Bounded pre-roll ready barrier (`PREROLL_TIMEOUT_SECS = 2.0`):**
   On `GO` and timeline scrubs, active visible video sources are pre-warmed via non-blocking
   `SourceSet::prewarm_sources`. If any are still buffering, the coordinator holds the show clock
   and soft-pauses audio with status *"Syncing audio & video..."* until all ready or `2.0 s` elapses.
4. **Two-way mutual buffer hold:**
   - **Audio stall:** When `Jukebox::is_buffering()` is true, `AvSyncCoordinator` freezes
     `master_clock`, pauses `CueRunner` (`cues_held = true`), and holds `SourceSet::time()` via
     `held_source_time` (*"Waiting for audio..."*) until audio advances, for at most
     `BUFFER_HOLD_TIMEOUT_SECS`: then the clock runs by the wall (*"Playing on without the
     music."*) with a warning, and the hold is armed again once the audio plays.
   - **Video stall (`StrictLock`):** After a `120 ms` grace window (`VIDEO_STALL_GRACE_SECS`),
     `Jukebox::soft_pause` holds audio with a `12 ms` micro-fade (`SOFT_PAUSE_FADE_SECS`, within
     `10-15 ms` to avoid clicks/pops), `CueRunner` and `SourceSet::time()` freeze, and status reads
     *"Waiting for <source>..."*.
   - **Bounded recovery cap (`BUFFER_HOLD_TIMEOUT_SECS = 8.0`):** If a video remains stalled for
     `8.0 s` (or reports a fatal `FrameSource::buffer_error()`), it is added to `ignored_videos`,
     a warning is emitted via `Editor::problem`, and playback resumes without deadlocking.
   - **Live DJ mode (`NeverPauseAudio`):** Audio never pauses on video stalls; recovered videos are
     re-seeked to the live audio master clock.
5. **User pause precedence:**
   `Jukebox::soft_paused` distinguishes buffer holds from explicit user pauses. A user `pause`
   promotes any buffer hold into a user pause so automatic recovery never unpauses a manually
   paused show.
6. **Non-blocking source tracking (`source_set_sync.rs` & `FrameSource`):**
   `FrameSource::is_buffering()` and `FrameSource::buffer_error()` are polled without blocking the
   UI thread and mirrored across `lumap-content` snapshots into `SourceSet`.

## Alternatives Considered

- **Blocking the frame loop waiting for `ffmpeg` frame 0:** Rejected because it freezes projector
  output, OSC/MIDI handling, and UI controls.
- **Unbounded wait on stalled video decoders:** Rejected because a corrupt or unplugged file would
  deadlock a live show forever; the `8.0 s` cap plus immediate `buffer_error()` skip guarantees
  progress with a clear warning.
- **Adding a top-level field to `Project`:** Rejected to keep `SCHEMA_VERSION = 2`.

## Consequences

- Long shows stay locked to soundtrack audio within `<= 20 ms`.
- Audio pops are avoided during strict buffer holds via sample-accurate `12 ms` ramps in
  `MixerEngine::set_soft_paused`.
- `source_set.rs` stays under the 1000-line limit by placing sync query helpers in
  `source_set_sync.rs`.
- Any new user-facing labels are registered in `docs/ordinary-names.txt` and `docs/terms.json`.
