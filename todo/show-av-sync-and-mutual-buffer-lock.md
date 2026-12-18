---
id: show-av-sync-and-mutual-buffer-lock
title: Authoritative show audio/video sync clock with pre-roll barrier and two-way mutual buffer hold
status: open
priority: 1
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-sources/src/jukebox.rs, crates/lumap-sources/src/source_set.rs]
depends: []
added: 2026-12-18
---

When running a show, audio and video must stay locked together as a top priority: if a video/source buffers, audio should wait smoothly (in strict sync mode); if audio buffers or stalls, video, cues, and beat-locked animations must wait for audio instead of drifting apart.

What to build:
1. New `crates/lumap-session/src/state/av_sync.rs` (<= 1000 lines, pure & testable clock coordinator):
   - `pub enum ShowAvSyncMode { StrictLock, NeverPauseAudio }` (default `StrictLock`, exposed in Settings / Show options with clear plain-English labels: `"Keep audio and video locked (wait on buffer)"` vs `"Never pause audio (live DJ)"`).
   - **Audio-driven master clock:** While soundtrack audio is actively playing and not stalled, the audio playback clock is the authoritative time source for `CueRunner` and active video/media decoders (targeting `<= 20 ms` drift over long shows without accumulating frame-time error).
   - **Pre-roll ready barrier on `GO` / cue jump:** Pre-warm active cue video sources (bounded `<= 2.0 s` wait showing `"Syncing audio & video..."`) so audio and every surface film start together on frame 0 rather than racing.
   - **Two-way mutual buffer hold:**
     - If **audio buffers/underruns/stalls**, freeze the show master clock so active video frames, cue follow-ons, and beat-synced visuals hold in place waiting for audio.
     - If **any active cue video buffers/stalls** past a short grace window (`~120 ms`) in `StrictLock` mode, soft-pause audio (`10-15 ms` micro-fade to prevent pops) and hold the show clock (`"Waiting for <source>..."`) until the decoder catches up (bounded safety timeout so a permanently broken file reports an error instead of hanging the show forever).
     - In `NeverPauseAudio` mode, keep audio running smoothly even if a video stalls and re-seek the video when it recovers.
2. Wire `AvSyncCoordinator` into `crates/lumap-session/src/state/music.rs`, `ambient.rs` (`tick_show`), `lumap-sources/src/jukebox.rs`, and `source_set.rs` (tracking per-source ready/stalled state without blocking the UI thread).
3. Deterministic tests verifying:
   - Stalled video triggers audio soft-pause + cue-clock hold in `StrictLock`, resuming in lockstep when ready.
   - Stalled audio freezes cue clock and video playback position until audio advances.
   - Long simulated show (`10+ min`) stays within `<= 20 ms` drift between audio and video.
   - `NeverPauseAudio` keeps audio running when video stalls and resyncs on recovery.
   - Permanently broken video trips bounded safety cap with a clear warning instead of deadlocking.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack sync mode, pre-roll barrier, and mutual buffer wait behavior.
  - `docs/perform/show-mode.md` -- show clock guarantees and live DJ mode option.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-show-av-sync-and-mutual-buffer-lock.md -- document authoritative clock ownership, grace windows, micro-fade pause semantics, and bounded recovery cap.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
