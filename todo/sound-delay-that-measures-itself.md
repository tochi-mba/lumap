---
id: sound-delay-that-measures-itself
title: lumap learns how late a speaker is and holds the light back by that much
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/panels/speakers_card.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-session/src/state/editor_ops.rs]
depends: []
added: 2026-12-15
---
What is wrong: **Over a Bluetooth speaker or a television the lights run ahead of the sound, and
nothing a person can reach corrects it.** The sums, the preference and the maths are written (not
built or run yet: `docs/plans/untested/sound-delay-that-measures-itself.md`), but the app uses none
of them. Measured Bluetooth delays range from about 30 to about 250 thousandths of a second
([SoundStage](https://www.soundstagesolo.com/index.php/features/185-latency-a-new-concern-for-audiophiles));
the owner's speaker is not measured.

**Why the user would notice.** On the Bluetooth speaker the flash and the drum are one thing again.

## Already written: use it, do not write it again

- `Jukebox::set_delay` (`crates/lumap-sources/src/jukebox.rs`): every place it tells is what the
  room hears, so cues, looks, room effects, the recorder and the beat strip follow.
- `sound_delays_ms` (by output name, the empty name being the default output) and
  `projector_delay_ms` in `crates/lumap-session/src/settings.rs`. Preferences, not the project.
- `crates/lumap-sources/src/audio/delay.rs`: `test_signal` (five rising chirps), `measure` (finds the
  delay in a recording, or refuses) and `light_waits` (the speaker's delay less the projector's).

## What is left

1. **The wiring.** One line before `self.jukebox.tick` in `tick_cues`
   (`crates/lumap-session/src/state/music.rs`): `self.jukebox.set_delay(...)` with
   `light_waits(&settings.sound_delays_ms, output, settings.projector_delay_ms)`. The editor does not
   hold the settings, so the app hands the number over in `apply_settings`
   (`crates/lumap-app/src/editor/mod.rs`) and when the output changes. Look at a pause in the moment
   before a late speaker is first heard: `hold_inner` in `jukebox.rs` holds the music at 0, not a
   little before it, so the cues may wait up to the delay too long after it.
2. **The screen, by eye**: *Match the light to the speaker* with *Light first* and *Sound first*, in
   shrinking steps from 40 ms, the number to type and *Start again*; the Speakers card. Needs nothing
   else.
3. **The screen, by ear**: `test_signal` through the mixer, recorded with the computer's microphone,
   opened only for those four seconds. It needs `hear-anything-the-computer-plays`, whose
   `crates/lumap-sources/src/live_input/system_sound.rs` already exists. If `measure` refuses, or there
   is no microphone, fall back to by eye.
4. ***Play songs through***: `MixedAudioOut` (`crates/lumap-sources/src/audio/mixer.rs`) has no
   `output_devices` or `on_device`. It gets `on_device` by starting its one ffplay with the same
   environment value `start_ffplay` uses (`player.rs`).
5. **The level and band meters** (`levels`, `bands`, read in `hear_music`,
   `crates/lumap-session/src/state/editor_ops.rs`) are not held back: looks driven by loudness, and by
   outside sound, still run ahead of a late speaker. lumap has the samples before the room hears
   them, so the pulse is released later.
6. **The guide, `docs/terms.json` and the CHANGELOG line**, once a person can reach it (the list at
   the end).

Items 1 and 2 are one change; 3, 4 and 5 are one each.

**Risk and fallback.** The microphone path has a delay of its own, so expect an error of perhaps
10 to 30 ms (to be measured on the rig, with whether `MATCH` in `delay.rs` suits a real room); the two
buttons fix the last bit. A speaker that changes codec changes its delay: offer the test again when
the output's name or format changes. Never open the microphone unasked.

**Done when.** With a player that is 0.2 s late, cue times and look beats move by 0.2 s in the app.
Visible: the owner sees it before and after. **Size** medium. **Value** 5. **Sure** 4.

## UI/UX

- Where: Perform, the Music card (`crates/lumap-app/src/editor/panels/steps/soundtrack.rs`): *Match the light to the speaker* and the choice *Play songs through*. The Speakers card (`panels/speakers_card.rs`) shows each output's delay beside its name.
- The microphone is never opened unasked. Pressing the button says first: "lumap will play five short sounds and listen through this computer's microphone for four seconds. Nothing is saved." *Listen* / *I will do it by eye*. Windows may show its own microphone question: say so.
- Results in words with the number: "This speaker is 190 ms late. Corrected." / "lumap could not hear the sounds clearly (is the speaker on, and the room quiet?). Try again, or do it by eye."
- By eye: a flash and a click repeat about once a second (never faster than 3 flashes a second; the flash is a soft patch, not a white wall) with two big buttons, *Light first* and *Sound first*, and *They match*. Arrow keys left and right do the same; Enter is *They match*. Each button has an accessible name. For an expert, the number is an editable field in ms.
- *Start again* puts the delay back to 0. A new output: "New speaker: JBL Flip. Match the light to it?" once, not a dialog in the way.
- Never offered during a live show (the chirps and the flash would be in the show): the button is off with the reason. A delay already measured is applied in the show.
- Phone remote: nothing in the first change.
- Guide: `docs/perform/music.md` and `docs/ambient/sound.md`. `docs/terms.json`. CHANGELOG under Added. Preferences, not the project: say so in `docs/get-started/files.md`.

## Test that drives the real way in

A session test, the delay coming from the preferences: with a speaker 0.2 s late, cue times and look
beats move by 0.2 s; a UI test drives the by-eye buttons with a fake output and reads the stored
delay; a test that the microphone is not opened before *Listen* is pressed (a fake that fails the test
if opened).

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-sound-delay-that-measures-itself.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C16: this to-do owns the sound delay (two numbers in the preferences, not live values); tool-one-ball is its hand-set screen and game-one-fair-clock builds on it. Its item 3 needs hear-anything-the-computer-plays, whose system_sound.rs already exists.

Note (2026-12-22, worktree-agent-ab2fdf18b0833967f): Written 2026-12-22, not built or run: see docs/plans/untested/sound-delay-that-measures-itself.md
