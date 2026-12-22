---
id: no-speakers-says-what-is-really-wrong
title: The sentence for no sound says that lumap's player did not start, not that the speakers are off
status: open
priority: 3
area: music
files: [crates/lumap-sources/src/audio/sink_watch.rs, crates/lumap-sources/src/audio/sink_pump.rs, docs/reference/troubleshooting.md]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** `NO_SPEAKERS` (`crates/lumap-sources/src/audio/sink_watch.rs` line 33) says: "lumap cannot reach the speakers and keeps trying. Check that they are on and chosen in the computer's sound settings." It is said when a sink will not open (`sink_pump.rs`, `pump_with`), and `FfplaySink::open_with` (`sink.rs` line 200) fails only when `ffplay`, the program that plays lumap's sound, cannot be started or closes at once. Speakers that are switched off do not do that. The real cause goes to the log only; `docs/reference/troubleshooting.md`, "No sound", item 5, has to explain it.

**What a person meets.** They check speakers that are fine, and never hear that `ffplay` is missing or blocked. "Chosen" is unclear too: chosen as what, and where?

**Done looks like.** The sentence says what happened and the next step for that cause, for example: "lumap could not start its sound player (ffplay) and keeps trying. If there is still no sound, see No sound in the guide." When the cause can be told apart (the program is not there, it may not be run, it closed at once), the step fits it. Where the sound device is named, it says "set as the output in the computer's sound settings". Said once a loss, as now.

**How it is proved.** `mixer_tests.rs` with a sink that never opens, for each cause; the test in `companion_tell_tests.rs` that puts the sentence after the companion's name still reads as one sentence.

`lost-sound-is-said-for-every-mixer` owns where the sentence is shown; this is only its words.

## Docs & ADRs to update

- `docs/reference/troubleshooting.md`, "No sound", item 5, which quotes it; then `site/` made again.
- `CHANGELOG.md` under Changed.
- ADR: none expected.
