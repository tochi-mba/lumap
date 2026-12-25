# 0008: Keep the heard beats, the metre and how sure listening was

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `better-ears-for-songs` (step one)

## Context

The show maker listened to every song for its beats, bars and metre, then kept only the tempo,
the bars and their loudness (`SongBeat`). Everything after that guessed: `known_beat` laid four even
beats in every bar (a waltz got a fourth beat that is not there), x2 and x0.5 put bars half way
or paired them, and *Tap BPM* threw the heard bars away and laid even ones at the tapped tempo, so a
one per cent tap error is about 2.4 seconds after four minutes and a song that drifts was lost. The
listener (`crates/lumap-sources/src/audio/listen.rs`) already returns the beats, the metre (3 or 4)
and a confidence (`HeardDetail { per_bar, sure }`); production called `listen`, which drops them.

## Decision

1. **Three optional fields on `SongBeat`** (`crates/lumap-core/src/beatmap.rs`): `beats` (every heard
   beat, seconds, to the millisecond), `per_bar` (`3` or `4`; `0` = not kept, told from bar spacing as
   before) and `sure` (`0..=1`, to a hundredth; `None` = not measured or put right by hand). All have
   serde defaults and are skipped when empty, so no `SCHEMA_VERSION` bump: an older file loads with
   them empty and behaves exactly as before. They are measurements, not controls: no parameter
   address. The fingerprint hashes `beats` and `per_bar` only when kept, so opening an older project
   does not call its made show out of date; `sure` is not hashed (it is not the music).
2. **The ear reports the detail.** `audio::Ear` gained `hear_detail` (required) with `hear` as a
   provided method; `Ffmpeg` calls `listen_detail`. `showmaker::song_beat` turns a `HeardDetail` into
   what is kept; a song with no clear beat keeps no beats and no metre. `autoshow::Song` carries
   `per_bar`, so the show maker counts a waltz's bars in three (its opening fade is one bar).
3. **Edits walk the heard beats.** With `beats` kept: x2 puts a beat between every two heard ones,
   x0.5 keeps every other one (the parity of the stronger bar), the metre switch and "move bar 1"
   regroup the heard beats, "Bar starts here" takes the heard beat within a quarter beat of the
   playhead, and a tapped tempo is laid both ways from its bar with every beat moved onto a heard
   beat within a tenth of a beat (`SNAP`): a tap a little off re-anchors on every beat instead of
   piling up, half or double the heard tempo lands on every other heard beat, and a song that drifts
   is followed. Without `beats` every edit is what it was.
4. **`known_beat` counts the song's own metre** (`crates/lumap-session/src/room/signals.rs`): on the
   heard beats when kept (local tempo from the two around the playhead, the song's tempo after the
   last), else `beats_per_bar()` even beats per bar. A song with no clear beat gives `None`: its bars
   are loudness windows, so the room's ear goes on guessing from the level instead of pulsing on a
   made-up beat.

5. **The parts of a song are kept the same way** (2026-12-22, `the-parts-of-a-song`): `parts`
   (`crates/lumap-core/src/song_parts.rs`: from, to, group, kind, sure) and `loudness` (decibels
   under full scale, to tell a gentle song from the loud ones of the evening). Both are optional and
   skipped when empty, and are hashed only when kept. Parts are in seconds, not bars, so an edit of
   the tempo carries them over untouched and the show maker takes the bar nearest to each; a cut
   dragged by hand (`the-song-strip`) only changes `to` of one part and `from` of the next. They are
   found by `crates/lumap-sources/src/audio/parts.rs` on the thread that listens. The show maker
   (`autoshow/parts.rs`) changes scene at the parts when there are some, else as before.

   *Added 2026-12-22:* `SongBeat` also has `moved_cuts`, each where a cut was heard and where a
   person put it. It is optional and left out when empty, so there is no schema bump. Whatever
   replaces a `SongBeat` with a fresh listen goes through `keeping_cuts_of`, which puts the moved
   cuts back on the nearest bar.

## Alternatives Considered

- **A novelty curve for the parts** (a checkerboard kernel along the self-similarity matrix, Foote
  2000). It looks at one cut at a time, needs a threshold for each song and turns a slow rise into
  noise. Cutting the whole song at once by dynamic programming (as in Marmoret, Cohen and Bimbot 2023)
  costs as little on a few hundred bars and has the lengths of parts in its price.

- **A schema bump with required fields.** Rejected: nothing needs them to be present, and an older
  file must keep its made show.
- **Store a tempo curve instead of beats.** Smaller, but a curve cannot hold where the beats really
  fell, which is what the bars and the pulse need. About 500 numbers a song is a few kilobytes.
- **Snap evenly laid tapped beats to the nearest heard beat.** Rejected: the error piles up until it
  passes the snap distance and the grid falls off the song; re-anchoring each step does not.
- **Decode at 22 050 Hz now.** The listener is tuned and tested at `LISTEN_RATE` (11 025 Hz, a 512
  window and 221 hop: the same 50 frames a second, scaled). Moving production to the exact Beat This!
  spectrum is left to step two, which needs it for the learned model and can test both.

## Consequences

- Project files grow by a few kilobytes per song heard; older files are unchanged until a song is
  heard again.
- Any new `SongBeat` edit must say what it does with `beats` (keep, regroup or shift them) and go
  through `remade`, which clears `sure`.
- Step two (a learned beat model through `tract-onnx`, fetched by `installer/fetch-models.ps1`) is a
  separate to-do; it fills the same three fields and is chosen when its `sure` is higher.
