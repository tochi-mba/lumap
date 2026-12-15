---
id: the-parts-of-a-song
title: lumap knows a song's parts, and that the big part comes back
status: open
priority: 2
area: music
files: [crates/lumap-core/src/beatmap.rs, crates/lumap-sources/src/showmaker.rs]
depends: [better-ears-for-songs]
added: 2026-12-15
---
The plan: The song's parts.

**What.** lumap knows the quiet start, the rise, the big part, the break, and that the big part
comes back.
**Why the user would notice.** The wall changes when the song does, and only then.
**How.** Per bar: 12 notes, 13 timbre numbers, loudness, kick, note starts, highs. First split
drums from the rest with median filters. Compare every bar with every other (a few hundred by a
few hundred, so cheap). Cut where the two sides differ most, moved to the nearest 4 or 8 bars; no
part under 4 bars. Group parts that repeat by average likeness: A B A C. Name each from what is
measured, in lumap's words: **Start**, **Quiet**, **Steady**, **Rising** (highs and note starts
climb, or the kick leaves, just before a louder part), **Big**, **Break** (the kick gone in the
middle), **End**. Loud means against the song's loudest *and* against the other songs of the
evening, so an even song stays even. Keep `parts: [{from, to, group, kind, sure}]` in `SongBeat`.
A song with no beat gets parts by seconds in place of bars, which ends `better-ears-for-songs`.
**Files.** new `audio/parts.rs` (pure), `beatmap.rs`, `showmaker.rs`.
**Needs.** `better-ears-for-songs` step one for the notes; works, less well, on today's bars.
**Risk and fallback.** Wrong cuts: parts with low `sure` are joined to their neighbour, and the
owner can drag a cut (`the-song-strip`).
**Done when.** Made songs with known parts (quiet 8, rising 8, big 16, quiet 8, rising 8, big 16,
end 4) come back with every cut within a bar and both bigs in one group. **Size** medium.
**Value** 5. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
