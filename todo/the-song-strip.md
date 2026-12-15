---
id: the-song-strip
title: The song strip: a dropped song is heard at once and shown as named parts you can put right
status: open
priority: 2
area: music
files: [crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-core/src/beatmap.rs, crates/lumap-session/src/state/beat.rs, crates/lumap-sources/src/showmaker.rs]
depends: []
added: 2026-12-15
---
'This is one' and listening as soon as a song is added need nothing else: do them first.

What is wrong: **The beat needs a made show.** Seen. Adding a song only reads its length. Until
*Make the show* is pressed the beat strip is empty and the tempo buttons are grey ("Make the show
first", `beat_strip.rs:241`), and a show of the owner's own cues gets guessed beats for its looks
even for a file on the disk. *Fix:* this task.

The plan: The song strip.

**What.** The song as a picture, with its parts in words, is where you make, read and correct a
show.
**Why the user would notice.** Drop a song and in seconds they see it understood; one drag puts it
right.
**How.** Listen as soon as a song is added, on the maker's thread at low priority, one at a time.
The strip (today's `beat_strip.rs`, moved up) shows loudness, parts as named blocks, hits as
ticks, the playhead. Click to hear from there. Drag a cut: it snaps to bars. *This is one*: press
on the first beat of a bar, or tap along; taps now choose the phase and match the kept beats
instead of replacing them, and all taps of one go are one undo step. The line below says how sure
it is, only when it is not: "Not sure where the bar starts. Tap along for four beats."
**Files.** `beat_strip.rs`, `soundtrack.rs`, `beatmap.rs` (`shifted`, `fit_taps`),
`state/beat.rs`, `showmaker.rs`.
**Needs.** `better-ears-for-songs` and `the-parts-of-a-song` for the parts; *This is one* and
instant listening need nothing and should go first.
**Risk and fallback.** Twenty songs dropped at once: a queue with "Listening: 3 of 20", songs stay
usable.
**Done when.** UI test: drop a song, no other click, the strip appears and has an accessible list
of parts; *This is one* moves every bar by whole beats and one undo takes it back. Keyboard:
arrows move between parts, Enter plays. **Size** medium. **Value** 4. **Sure** 5.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
