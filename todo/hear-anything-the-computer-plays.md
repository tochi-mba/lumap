---
id: hear-anything-the-computer-plays
title: Hear anything the computer plays: real sound in bands with its beat, not a level meter
status: open
priority: 2
area: music
files: [crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-sources/src/now_playing/mod.rs, crates/lumap-session/src/room/signals.rs]
depends: []
added: 2026-12-15
---

What is wrong: **Music from other apps is barely heard.** Seen. The computer's sound level is read
by a hidden PowerShell that sleeps 80 thousandths of a second between readings
(`crates/lumap-sources/src/live_input/now_playing.rs:254`), and every twelfth turn the same loop
asks Windows for the track, waiting up to three seconds per question (202, 246), so the meter can
freeze. Each reading is only the peak of the last device period
([Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nf-endpointvolume-iaudiometerinformation-getpeakvalue)),
usually a small part of those 80, so most of the sound, and many kicks, fall between readings.
There are no bass or treble bands from it, so the Audio scope falls back to one level, and the Now
Playing widget draws its bars from the history of that one level (`now_playing/mod.rs:145`). A
beat is guessed as "louder than the last second" (`room/signals.rs:203`). The switch is off at
first and named "Move the looks with music from other apps", with PowerShell mentioned in its
tooltip (`soundtrack.rs:318`).

The plan: Hear anything the computer plays.

**What.** Real sound, not a meter: what Spotify, a browser or a game plays, in bands, with its
beat.
**Why the user would notice.** Put a song on anywhere and the wall is in time, with the bass in
the bass.
**How.** `live_input/system_sound.rs` behind a trait `SystemSound { fn read(&mut self, into: &mut
Vec<f32>) -> SoundState }` (playing, silent, no device, refused), with a fake for tests and a stub
off Windows. On Windows use the `wasapi` crate on its own thread: loopback of everything except
lumap's process tree where Windows allows it, else of the default output, ignored while lumap's
own songs sound, as today. Reopen when the default output changes; no packets for a quarter of a
second means silence. A `LiveEar` on that thread: 1 024-sample windows, hop about 10 ms, four
groups of bands (kick, low, middle, high), rises after the SuperFlux idea, then the local-pulse
method over the last six seconds for tempo and place in the beat. It *predicts* the next beat and
corrects itself gently, so lights are on the beat and not after it. It writes the same
`SongPlace` as the made shows use it (`song_lock.rs`), with `known` true only once eight beats in a row agreed, plus
real bands for the scope, the Now Playing bars and the looks. The PowerShell meter stays for the
track's name and as the fallback. New words for the switch: **React to any music this computer
plays**. Under it: "lumap listens only while this is on. The sound is never saved or sent."
**Files.** new `live_input/system_sound.rs`, new `audio/live_ear.rs`, `sources` (`hear_outside`),
`editor_ops.rs:hear_music`, `now_playing/mod.rs`, `soundtrack.rs`, `docs/platforms.json`,
`deny.toml` check.
**Needs.** The crate (MIT). Windows only at first; the Mac would be a second arm.
**Risk and fallback.** Some protected streams may read silent: say "This app does not let its
sound be heard" when the old meter moves and the samples are silent. Cost on the laptop is not
measured; it is one small transform every 10 ms.
**Done when.** Fed a recorded-shape fake (kick, bass, voice; 90, 128, 174; a stop and a start),
beats are within 35 ms of the truth from the fifth second on. Visible: the kick moves one thing,
the hats another. **Size** large. **Value** 5. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-hear-anything-the-computer-plays.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
