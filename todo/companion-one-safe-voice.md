---
id: companion-one-safe-voice
title: The companion's voice starts at once, says don't properly, and stops the moment it is told to
status: open
priority: 1
area: companion
files: [crates/lumap-sources/src/live_input/os.rs, crates/lumap-sources/src/live_input/mod.rs, crates/lumap-session/src/state/companion_view.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-sources/src/companion.rs]
depends: []
added: 2026-12-15
---
The hole this report found first, words that could run as a command, is closed: the words now
travel beside the script and never in it (speech_commands in
crates/lumap-sources/src/live_input/os.rs). What is left is the voice itself.

What is wrong: **The voice cannot be stopped and talks over itself.** Seen in code; the window
flash is suspected. *Clear speech*, an empty `say` and switching the companion off leave the voice
running. Two sayings play at once. The mouth and `speech_finished` follow a count of words
(`companion.rs:500`), not the voice, so a short bubble can be gone before the voice starts.
`os.rs:23` also skips the project's own `background` helper, which exists because a console child
"would otherwise pop up its own black terminal, possibly over a projector"
(`live_input/mod.rs:23-26`). *Fix:* this task.

The plan: One safe voice.

**What.** One small speech helper that stays open, takes text as data, and can be stopped in an
instant.
**Why the user would notice.** It starts talking at once, says "don't" properly, never talks over
itself, its mouth moves with its words, and "shh" works.
**How.** New `sources/voice.rs`: trait `Speaker { say(id, text), stop() }`, `WindowsSpeaker`,
`FakeSpeaker`. `WindowsSpeaker` starts PowerShell once, through `live_input::background`, with a
fixed script that loops over standard input. Each line is an id and the text in base64; the script
decodes it, calls `SetOutputToWaveFile` on a file in the cache folder, speaks, and prints the id.
The text is never part of a script. lumap plays the file through `AudioOut` as `GameSfxPlayer`
does, so dropping the voice stops it, it can go to any output, and songs and ambient sounds are
turned down under it with `set_volume_over` (to about 35 %, back in 0.6 s). Read the file's
loudness in 20 ms steps for the mouth. Queue: one speaking, one waiting; a newer answer replaces
the waiting one. *Clear speech*, an empty `say`, Mute, Off and Blackout call `stop`.
`speech_finished` fires when the sound ends. Start the helper when the companion is switched on,
so its slow start is over before the first word. Restart it once if it dies; then show *Voice is
not working* on the card. The Mac and Linux branches get the text on standard input too (`say -f
-`).
**Files.** `sources/voice.rs`, `sources/live_input/os.rs`, `session/state/companion_view.rs`,
`companion.rs`, `companion_runtime.rs`, `sources/companion.rs` (mouth from loudness).
**Needs.** Nothing new.
**Risk and fallback.** If a file cannot be written or played: bubble only, and say so on the card.
**Done when.** Tests: for text with every quote mark PowerShell knows, the script sent is byte for
byte the same fixed script; `stop` drops the voice; two sayings never overlap; the mouth is shut
in silence. Visible: the curly-apostrophe sentence is heard. **Size** medium. **Value** 5.
**Sure** 5.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.
