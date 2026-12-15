---
id: sound-comes-from-where-it-is
title: "A sound comes from where its thing is, live: pieces, creatures, games and notices"
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/project/ambient_sound.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-sources/src/audio/bake.rs, crates/lumap-sources/src/ambient_sound.rs, crates/lumap-sources/src/game_sfx.rs]
depends: []
added: 2026-12-15
---
The base of everything round-the-room: do this one first. It already helps on two speakers.

What is wrong (read from the code on 2026-12-15): a sound's place is worked out once and baked into
a stereo file by ffmpeg (`audio/bake.rs`: volume, balance, one low-pass). So only a thing whose path
is known before it starts can move. A creature that decides where to go, a game's hit, a notice and
the companion all sound from the middle. The mixer (`mixer.rs`) only knows ready-made left and right
samples.

What: the mixer places each sound while it plays. Every voice carries a place; the place can change
at any moment; each speaker gets its share.

How:
- New pure module `crates/lumap-core/src/room_sound.rs`. A `Place` is a direction and a distance as
  heard from the seat: `round` in degrees (0 the middle of the wall, 90 right, 180 behind, -90 left)
  and `far` (0 near, 1 the end of the hallway), plus `spread` (0 a point, 1 all round). A `Layout` is a
  list of speakers, each with its `round`. `shares(place, layout)` gives one gain per speaker: the two
  speakers on either side of the direction share it so that the squares of the gains add up to 1;
  `spread` mixes towards an equal share. A layout of two is today's stereo. A gap of more than 150
  degrees between neighbours is not jumped: the sound fades a little and goes round the near side.
- `place_on_wall(x, depth, hidden)` replaces `hearing`'s pan for things on the picture, with the same
  loudness and dullness numbers as today, so old shows sound the same on two speakers.
- `mixer.rs`: a clip is kept as mono when it is a point, its gains glide over 20 ms (never a step), and
  a one-pole low-pass per voice does what the baked one did. `CHANNELS` becomes the layout's length.
  Songs stay a left and right pair.
- `Voice::set_place`. `AmbientSound` sends the track's place each frame instead of baking commands;
  `GameSfxPlayer` takes the place of the event (`arcade` knows it); a notice sounds from its banner,
  the companion's voice from where the companion is drawn.
- `bake.rs` shrinks to: cut to the loop, fold the seam.

Files: the ones above, `arcade/types.rs` (an event with a place), `state/ambient*.rs`.
Needs: nothing. `game-sound-that-plays-along` and `companion-one-safe-voice` touch the same player: do
not run beside them.
Risk and fallback: more work per block. Cap at 24 placed voices, the quietest lets go first.
Done when: tests show the gains of a sound carried once round a layout of 2, 4 and 6 never jump by
more than 0.05 a block and keep their power within 1 dB (away from a gap); a baked and a live version
of the same track agree within 1 dB on two speakers; a hit on the left of the wall is louder left.
Size: large. Value: 4. Sure: 4.
