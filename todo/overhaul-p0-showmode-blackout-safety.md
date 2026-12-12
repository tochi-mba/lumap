---
id: overhaul-p0-showmode-blackout-safety
title: Fix Show Mode sliders, true Panic Blackout, audio mute, and playlist continuity
status: open
priority: 1
area: show
files: [crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/playlist.rs, crates/lumap-core/src/cues.rs, crates/lumap-core/src/autoshow/mod.rs]
depends: []
added: 2026-12-12
---
Resolve P0 live-performance safety hazards in Show Mode and Blackout.

What & Why:
- `show_mode.rs:172,212` `param_slider` for `Master` and `Ambient level` calls `set_param`, which silently returns `false` in `show_mode` (`state/mod.rs:640`).
- `cues::capture()` (`cues.rs:94-95`) and `autoshow::cue_list()` (`autoshow/mod.rs:672-673`) record `/show/blackout: false` and `/show/master: 1.0`, so the next follow-on cue cancels Panic Blackout and restores projector output.
- Under Blackout, `outputs.rs:458,483,496,519,525` still draws `edit_on_wall` handles/wireframes, `hand_cursor`, `Identify`, and test patterns, while `Jukebox` (`jukebox.rs:230`) continues blasting audio at volume `1.0`.
- `show_mode.rs` lacks a `"Stop show"` control and hides `editor.countdown_remaining()` / cancel controls (`editor/state/mod.rs:583` misses `countdown.is_some()`).
- `apply_playlist_command` (`editor/playlist.rs:125-130`) drops `self.editor.show_mode` when switching to the next show, and OSC/MIDI/Remote `/cue/go` (`state/control.rs:25,353`) skip configured countdowns.

Changes:
1. Route live-safe `param_slider` targets (`/show/master`, `/ambient/level`, `/ambient/sound_level`) through `handle_control` when `show_mode` is active.
2. Remove `/show/blackout` and `/show/master` from `cues::capture()` and `autoshow::cue_list()`, keeping them strictly on the master bus; fade/mute all audio (`Jukebox`, `AmbientSound`, `GameSfxPlayer`) and suppress `edit_on_wall`, `hand_cursor`, `Identify`, and test patterns when `blackout == true`.
3. Add `"Stop show"` + active countdown readout/cancel to `show_mode.rs`, add `countdown.is_some()` to `show_busy()`, preserve `show_mode` in `playlist.rs`, and route OSC/MIDI/Remote `GO` via `cue_go_with_countdown`.

Done looks like:
- Tests verifying `Master` & `Ambient` sliders work in Show Mode, Blackout suppresses handles/audio and survives follow-on cues, and multi-show playlists remain in Show Mode.
