---
id: sound-delay-that-measures-itself
title: lumap learns how late a speaker is and holds the light back by that much
status: open
priority: 2
area: music
files: [crates/lumap-sources/src/audio/sink.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-sources/src/audio/player.rs, crates/lumap-sources/src/jukebox.rs, crates/lumap-sources/src/recorder/sound.rs]
depends: []
added: 2026-12-15
---
What is wrong: **Over a Bluetooth speaker or a television the lights run ahead of the sound, and
nothing can correct it.** Seen (no setting exists); how far ahead on the owner's speaker is not
measured. `sink.rs` trusts the time ffplay reports, and ffplay cannot know what the speaker adds.
Measured Bluetooth delays range from about 30 to about 250 thousandths of a second
([SoundStage](https://www.soundstagesolo.com/index.php/features/185-latency-a-new-concern-for-audiophiles)).
Songs also cannot be sent to a chosen output: `MixedAudioOut` (`mixer.rs:594`) does not implement
`output_devices` or `on_device`, though `player.rs:168` does.

The plan: Sound delay that measures itself.

**What.** lumap learns how late a speaker is and holds the light back by that much.
**Why the user would notice.** On the Bluetooth speaker the flash and the drum are one thing
again.
**How.** Two numbers in the preferences, not the project: one delay per sound output, one for the
projector. One place applies them: `Jukebox` reports a *heard* position that is the played
position minus the delay, and cues, looks, room effects, recorder and beat strip all read that.
For outside sound the delay is a gift: lumap has the samples before the room hears them, so the
pulse is simply released later. *Match the light to the speaker* (Music card, and offered by
itself the first time an unknown output is used): five short rising chirps at uneven gaps through
the mixer; the computer's microphone, opened only for those four seconds with the same crate,
finds each by comparing with the known chirp; the middle value is the delay. If fewer than three
agree within 15 ms, or there is no microphone, fall back to a flash and a click together on the
wall with two big buttons, *Light first* and *Sound first*, in shrinking steps from 40 ms. Show
the answer in words: "This speaker is 190 ms late. Corrected." Add **Play songs through** with the
outputs `player.rs` can already list; `MixedAudioOut` gets `on_device` by starting its one ffplay
with the same environment value `start_ffplay` uses.
**Files.** `jukebox.rs`, `mixer.rs`, `sink.rs`, new `audio/delay.rs` (chirp and matching, pure),
the preferences file, `soundtrack.rs`, `recorder/sound.rs` (it must keep using what the room
heard).
**Needs.** `hear-anything-the-computer-plays`'s crate for the microphone; the button test alone
needs nothing and can go first.
**Risk and fallback.** The microphone path has a delay of its own, so expect an error of perhaps
10 to 30 ms (to be measured on the rig); the two buttons fix the last bit. A speaker that changes
codec changes its delay: offer the test again when the output's name or format changes. Never open
the microphone unasked.
**Done when.** Pure test: chirps at 0, 34, 190 and 400 ms in noise are found within 5 ms. With a
player that is 0.2 s late, cue times and look beats move by 0.2 s. Visible: the owner sees it
before and after. **Size** medium. **Value** 5. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## UI/UX (beyond what the task already words)

- Where: Perform, the Music card (`crates/lumap-app/src/editor/panels/steps/soundtrack.rs`): *Match the light to the speaker* and the choice *Play songs through*. The Speakers card (`panels/speakers_card.rs`) shows each output's delay beside its name.
- The microphone is never opened unasked. Pressing the button says first: "lumap will play five short sounds and listen through this computer's microphone for four seconds. Nothing is saved." *Listen* / *I will do it by eye*. Windows may show its own microphone question: say so.
- Results in words with the number: "This speaker is 190 ms late. Corrected." / "lumap could not hear the sounds clearly (is the speaker on, and the room quiet?). Try again, or do it by eye."
- By eye: a flash and a click repeat about once a second (never faster than 3 flashes a second; the flash is a soft patch, not a white wall) with two big buttons, *Light first* and *Sound first*, and *They match*. Arrow keys left and right do the same; Enter is *They match*. Each button has an accessible name. For an expert, the number is an editable field in ms.
- *Start again* puts the delay back to 0. A new output: "New speaker: JBL Flip. Match the light to it?" once, not a dialog in the way.
- Never offered during a live show (the chirps and the flash would be in the show): the button is off with the reason. A delay already measured is applied in the show.
- Phone remote: nothing in the first change.
- Guide: `docs/perform/music.md` and `docs/ambient/sound.md`. `docs/terms.json`. CHANGELOG under Added. Preferences, not the project: say so in `docs/get-started/files.md`.

## Test that drives the real way in

The pure chirp test in the task; a session test with a player that is 0.2 s late finds cue times and look beats moved by 0.2 s; a UI test drives the by-eye buttons with a fake output and reads the stored delay; a test that the microphone is not opened before *Listen* is pressed (a fake that fails the test if opened).

## Split when taken

(1) The heard position in `Jukebox`, the two numbers in the preferences, and the by-eye buttons (needs nothing else). (2) *Play songs through* (`MixedAudioOut` gets `on_device`). (3) The chirps and the microphone, after hear-anything-the-computer-plays brings the crate.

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
